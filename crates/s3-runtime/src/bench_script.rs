//! The script of the bench: the lines of it and the steps they become.

use super::*;
pub(super) fn parse(text: &str) -> Result<Script, String> {
    let mut steps: Vec<Step> = Vec::new();
    let mut pending = Wait::default();
    let mut timeout = Timeout::None;
    for (index, raw) in text.lines().enumerate() {
        let number = index + 1;
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let fail = |message: &str| format!("line {number}: {message}");
        match words[0] {
            "wait" => {
                let token = words
                    .get(1)
                    .ok_or_else(|| fail("wait needs a time or a number of frames"))?;
                let wait = parse_wait(token).map_err(|error| fail(&error))?;
                pending.seconds += wait.seconds;
                pending.frames += wait.frames;
            }
            "timeout" => {
                let token = words
                    .get(1)
                    .ok_or_else(|| fail("timeout needs a time or a number of frames"))?;
                let wait = parse_wait(token).map_err(|error| fail(&error))?;
                if !matches!(timeout, Timeout::None) {
                    return Err(fail("only one timeout for a script"));
                }
                timeout = if wait.frames > 0 && wait.seconds == 0.0 {
                    Timeout::Frames(wait.frames)
                } else if wait.frames == 0 {
                    Timeout::Seconds(wait.seconds)
                } else {
                    return Err(fail("timeout takes seconds or frames, not both"));
                };
            }
            "move" => {
                let (x, y) = parse_point(&words, 1).map_err(|error| fail(&error))?;
                push(&mut steps, &mut pending, Op::Move { x, y });
            }
            "click" => {
                let (x, y) = parse_point(&words, 1).map_err(|error| fail(&error))?;
                let button = parse_button(words.get(3).copied()).map_err(|error| fail(&error))?;
                push(&mut steps, &mut pending, Op::Move { x, y });
                // The press and the release wait a moment and not a frame: the
                // game can stop drawing while it waits for the mouse, and a
                // frame that never comes would leave the button pressed and
                // the game waiting for it.
                push_after(&mut steps, 0.05, Op::Button { button, down: true });
                push_after(&mut steps, 0.05, Op::Button { button, down: false });
            }
            "mouse_down" | "mouse_up" => {
                let down = words[0] == "mouse_down";
                let at = if words.len() == 3 {
                    Some(parse_point(&words, 1).map_err(|error| fail(&error))?)
                } else if words.len() == 1 {
                    None
                } else {
                    return Err(fail("mouse_down and mouse_up take x y or nothing"));
                };
                if let Some((x, y)) = at {
                    push(&mut steps, &mut pending, Op::Move { x, y });
                }
                push(&mut steps, &mut pending, Op::Button { button: 1, down });
            }
            "drag" => {
                if words.len() < 5 {
                    return Err(fail("drag needs x1 y1 x2 y2 [button] [steps]"));
                }
                let x1 = parse_i32(words[1]).map_err(|error| fail(&error))?;
                let y1 = parse_i32(words[2]).map_err(|error| fail(&error))?;
                let x2 = parse_i32(words[3]).map_err(|error| fail(&error))?;
                let y2 = parse_i32(words[4]).map_err(|error| fail(&error))?;
                let (button, count) = parse_drag_tail(&words[5..]).map_err(|error| fail(&error))?;
                push(&mut steps, &mut pending, Op::Move { x: x1, y: y1 });
                push_next_frame(&mut steps, Op::Button { button, down: true });
                for step in 1..=count {
                    let fraction = step as f64 / count as f64;
                    let x = x1 + ((x2 - x1) as f64 * fraction).round() as i32;
                    let y = y1 + ((y2 - y1) as f64 * fraction).round() as i32;
                    push_next_frame(&mut steps, Op::Move { x, y });
                }
                push_next_frame(&mut steps, Op::Button { button, down: false });
            }
            "button" => {
                if words.len() < 7 {
                    return Err(fail("button needs left top right bottom hovered text"));
                }
                let number = |at: usize| parse_i32(words[at]).map_err(|error| fail(&error));
                let rect = [number(1)?, number(2)?, number(3)?, number(4)?];
                let hovered = number(5)? != 0;
                let text = words[6..].join(" ");
                push(
                    &mut steps,
                    &mut pending,
                    Op::LauncherButton { rect, hovered, text },
                );
            }
            "wheel" => {
                let delta = parse_i32(
                    words
                        .get(1)
                        .ok_or_else(|| fail("wheel needs the steps of the wheel"))?,
                )
                .map_err(|error| fail(&error))?;
                push(&mut steps, &mut pending, Op::Wheel { delta });
            }
            "dot" | "dotnear" => {
                let near = words[0] == "dotnear";
                let at = if near { 3 } else { 1 };
                if near && !(10..=11).contains(&words.len()) {
                    return Err(fail("dotnear takes x y x0 y0 x1 y1 r g b [tolerance]"));
                }
                if !near && !(8..=9).contains(&words.len()) {
                    return Err(fail("dot takes x0 y0 x1 y1 r g b [tolerance]"));
                }
                let number = |at: usize| -> Result<i32, String> {
                    parse_i32(words[at]).map_err(|error| fail(&error))
                };
                let near_at = if near {
                    Some((number(1)?, number(2)?))
                } else {
                    None
                };
                let region = [number(at)?, number(at + 1)?, number(at + 2)?, number(at + 3)?];
                let channel = |at: usize| -> Result<u8, String> {
                    u8::try_from(number(at)?).map_err(|_| fail("a colour channel is 0..255"))
                };
                let rgb = [channel(at + 4)?, channel(at + 5)?, channel(at + 6)?];
                let tolerance = if words.len() == at + 8 {
                    i16::try_from(number(at + 7)?).map_err(|_| fail("tolerance is 0..255"))?
                } else {
                    14
                };
                if tolerance < 0 || tolerance > 255 {
                    return Err(fail("tolerance is 0..255"));
                }
                push(
                    &mut steps,
                    &mut pending,
                    Op::Dot { region, rgb, tolerance, near: near_at },
                );
            }
            "key" | "key_down" | "key_up" => {
                let token = words.get(1).ok_or_else(|| fail("key needs a key code or a name"))?;
                let code = parse_key(token).map_err(|error| fail(&error))?;
                if words[0] != "key_up" {
                    push(&mut steps, &mut pending, Op::Key { code, down: true });
                }
                if words[0] != "key_down" {
                    push(&mut steps, &mut pending, Op::Key { code, down: false });
                }
            }
            "screenshot" => {
                let name = words
                    .get(1)
                    .ok_or_else(|| fail("screenshot needs a name"))?;
                if !valid_name(name) {
                    return Err(fail("a screenshot name takes only letters, digits, - and _"));
                }
                push(
                    &mut steps,
                    &mut pending,
                    Op::Screenshot {
                        name: name.to_string(),
                    },
                );
            }
            "quit" => push(&mut steps, &mut pending, Op::Quit),
            other => return Err(fail(&format!("unknown command: {other}"))),
        }
    }
    if pending.seconds > 0.0 || pending.frames > 0 {
        push(&mut steps, &mut pending, Op::Pass);
    }
    Ok(Script { steps, timeout })
}

pub(super) fn push(steps: &mut Vec<Step>, pending: &mut Wait, op: Op) {
    steps.push(Step {
        wait: std::mem::take(pending),
        op,
    });
}

pub(super) fn push_after(steps: &mut Vec<Step>, seconds: f64, op: Op) {
    steps.push(Step {
        wait: Wait {
            seconds,
            frames: 0,
        },
        op,
    });
}

pub(super) fn push_next_frame(steps: &mut Vec<Step>, op: Op) {
    steps.push(Step {
        wait: Wait {
            seconds: 0.0,
            frames: 1,
        },
        op,
    });
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_')
}

pub(super) fn parse_wait(token: &str) -> Result<Wait, String> {
    let lower = token.to_ascii_lowercase();
    let fail = || format!("{token}: use a number with ms, s or f");
    if let Some(value) = lower.strip_suffix("ms") {
        let seconds = value.parse::<f64>().map_err(|_| fail())? / 1000.0;
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(fail());
        }
        return Ok(Wait { seconds, frames: 0 });
    }
    if let Some(value) = lower.strip_suffix('s') {
        let seconds = value.parse::<f64>().map_err(|_| fail())?;
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(fail());
        }
        return Ok(Wait { seconds, frames: 0 });
    }
    if let Some(value) = lower.strip_suffix('f') {
        let frames = value.parse::<u64>().map_err(|_| fail())?;
        return Ok(Wait { seconds: 0.0, frames });
    }
    Err(fail())
}

pub(super) fn parse_i32(token: &str) -> Result<i32, String> {
    token
        .parse::<i32>()
        .map_err(|_| format!("{token}: a whole number is needed"))
}

pub(super) fn parse_point(words: &[&str], at: usize) -> Result<(i32, i32), String> {
    let x = parse_i32(words.get(at).ok_or("x is missing")?)?;
    let y = parse_i32(words.get(at + 1).ok_or("y is missing")?)?;
    Ok((x, y))
}

pub(super) fn parse_button_name(token: &str) -> Option<u32> {
    match token.to_ascii_lowercase().as_str() {
        "left" | "l" => Some(1),
        "right" | "r" => Some(2),
        "middle" | "m" => Some(3),
        _ => None,
    }
}

pub(super) fn parse_button(token: Option<&str>) -> Result<u32, String> {
    let Some(token) = token else {
        return Ok(1);
    };
    if let Some(button) = parse_button_name(token) {
        return Ok(button);
    }
    match token {
        "1" => Ok(1),
        "2" => Ok(2),
        "3" => Ok(3),
        other => Err(format!("{other}: a button is left, right or middle")),
    }
}

pub(super) fn parse_drag_tail(tail: &[&str]) -> Result<(u32, u32), String> {
    let mut index = 0usize;
    let mut button = 1u32;
    if index < tail.len() {
        if let Some(found) = parse_button_name(tail[index]) {
            button = found;
            index += 1;
        }
    }
    let mut count = 8u32;
    if index < tail.len() {
        count = tail[index]
            .parse::<u32>()
            .map_err(|_| format!("{}: the steps of the drag are a number", tail[index]))?;
        index += 1;
    }
    if index != tail.len() {
        return Err(format!("unexpected: {}", tail[index]));
    }
    if count == 0 || count > 1000 {
        return Err("the steps of a drag are from 1 to 1000".to_string());
    }
    Ok((button, count))
}

pub(super) fn parse_key(token: &str) -> Result<u32, String> {
    let upper = token.to_ascii_uppercase();
    let named = match upper.as_str() {
        "ENTER" | "RETURN" => Some(0x0D),
        "ESC" | "ESCAPE" => Some(0x1B),
        "SPACE" => Some(0x20),
        "TAB" => Some(0x09),
        "BACKSPACE" | "BACK" => Some(0x08),
        "DELETE" | "DEL" => Some(0x2E),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PAGEUP" | "PGUP" => Some(0x21),
        "PAGEDOWN" | "PGDN" => Some(0x22),
        "LEFT" => Some(0x25),
        "UP" => Some(0x26),
        "RIGHT" => Some(0x27),
        "DOWN" => Some(0x28),
        "SHIFT" => Some(0x10),
        "F1" => Some(0x70),
        "F2" => Some(0x71),
        "F3" => Some(0x72),
        "CTRL" | "CONTROL" => Some(0x11),
        "ALT" => Some(0x12),
        _ => None,
    };
    if let Some(code) = named {
        return Ok(code);
    }
    if let Some(rest) = upper.strip_prefix('F') {
        if let Ok(number) = rest.parse::<u32>() {
            if (1..=12).contains(&number) {
                return Ok(0x6F + number);
            }
        }
    }
    let numeric = if let Some(hex) = upper.strip_prefix("0X") {
        u32::from_str_radix(hex, 16).ok()
    } else {
        upper.parse::<u32>().ok()
    };
    if let Some(code) = numeric {
        return Ok(code);
    }
    let mut letters = upper.chars();
    if let (Some(letter), None) = (letters.next(), letters.next()) {
        if letter.is_ascii_alphanumeric() {
            return Ok(letter as u32);
        }
    }
    Err(format!("{token}: unknown key"))
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_moves_and_presses_the_button() {
        let script = parse("click 320 240 right").unwrap();
        assert_eq!(script.steps.len(), 3);
        assert_eq!(script.steps[0].wait, Wait::default());
        assert_eq!(script.steps[0].op, Op::Move { x: 320, y: 240 });
        assert_eq!(
            script.steps[1].wait,
            Wait {
                seconds: 0.05,
                frames: 0
            }
        );
        assert_eq!(
            script.steps[1].op,
            Op::Button {
                button: 2,
                down: true
            }
        );
        assert_eq!(
            script.steps[2].wait,
            Wait {
                seconds: 0.05,
                frames: 0
            }
        );
        assert_eq!(
            script.steps[2].op,
            Op::Button {
                button: 2,
                down: false
            }
        );
        let waited = parse("wait 200ms\nclick 10 20").unwrap();
        assert_eq!(waited.steps.len(), 3);
        assert_eq!(
            waited.steps[0].wait,
            Wait {
                seconds: 0.2,
                frames: 0
            }
        );
        assert_eq!(
            waited.steps[1].wait,
            Wait {
                seconds: 0.05,
                frames: 0
            }
        );
        assert_eq!(
            waited.steps[2].wait,
            Wait {
                seconds: 0.05,
                frames: 0
            }
        );
    }


    #[test]
    fn waits_and_timeout_take_seconds_or_frames() {
        let script = parse("timeout 5s
wait 250ms
wait 2f
move 1 2
").unwrap();
        assert_eq!(script.timeout, Timeout::Seconds(5.0));
        assert_eq!(
            script.steps[0].wait,
            Wait {
                seconds: 0.25,
                frames: 2
            }
        );
        assert_eq!(script.steps[0].op, Op::Move { x: 1, y: 2 });
        let frames = parse("timeout 10f
key ENTER").unwrap();
        assert_eq!(frames.timeout, Timeout::Frames(10));
        assert_eq!(frames.steps[0].op, Op::Key { code: 0x0D, down: true });
        assert_eq!(frames.steps[1].op, Op::Key { code: 0x0D, down: false });
    }


    #[test]
    fn a_drag_walks_a_frame_at_a_time() {
        let script = parse("drag 0 0 10 20 left 2").unwrap();
        assert_eq!(script.steps[0].wait, Wait::default());
        assert_eq!(
            script.steps[0].op,
            Op::Move { x: 0, y: 0 }
        );
        assert_eq!(
            script.steps[1].wait,
            Wait {
                seconds: 0.0,
                frames: 1
            }
        );
        assert_eq!(
            script.steps[1].op,
            Op::Button {
                button: 1,
                down: true
            }
        );
        assert_eq!(
            script.steps[2].wait,
            Wait {
                seconds: 0.0,
                frames: 1
            }
        );
        assert_eq!(script.steps[2].op, Op::Move { x: 5, y: 10 });
        assert_eq!(
            script.steps[3].wait,
            Wait {
                seconds: 0.0,
                frames: 1
            }
        );
        assert_eq!(script.steps[3].op, Op::Move { x: 10, y: 20 });
        assert_eq!(
            script.steps[4].wait,
            Wait {
                seconds: 0.0,
                frames: 1
            }
        );
        assert_eq!(
            script.steps[4].op,
            Op::Button {
                button: 1,
                down: false
            }
        );
    }


    #[test]
    fn the_wheel_takes_its_delta() {
        let script = parse("wheel -120").unwrap();
        assert_eq!(script.steps[0].op, Op::Wheel { delta: -120 });
    }


    #[test]
    fn bad_lines_are_refused_with_the_number() {
        assert!(parse("jump 1 2").unwrap_err().contains("line 1"));
        assert!(parse("screenshot ../x").unwrap_err().contains("line 1"));
        assert!(parse("timeout 1s
timeout 2s").unwrap_err().contains("line 2"));
        assert!(parse("wait soon").is_err());
    }


    #[test]
    fn keys_have_names_and_codes() {
        assert_eq!(parse_key("ENTER").unwrap(), 0x0D);
        assert_eq!(parse_key("f3").unwrap(), 0x72);
        assert_eq!(parse_key("0x41").unwrap(), 0x41);
        assert_eq!(parse_key("a").unwrap(), 0x41);
        assert_eq!(parse_key("64").unwrap(), 64);
        assert!(parse_key("nonesuch").is_err());
    }


    #[test]
    fn dot_and_dotnear_keep_single_step() {
        let dot = parse("dot 10 20 30 40 56 252 136").unwrap();
        assert_eq!(dot.steps.len(), 1);
        assert_eq!(
            dot.steps[0].op,
            Op::Dot {
                region: [10, 20, 30, 40],
                rgb: [56, 252, 136],
                tolerance: 14,
                near: None,
            }
        );

        let near = parse("dotnear 15 25 10 20 30 40 56 252 136 10").unwrap();
        assert_eq!(near.steps.len(), 1);
        assert_eq!(
            near.steps[0].op,
            Op::Dot {
                region: [10, 20, 30, 40],
                rgb: [56, 252, 136],
                tolerance: 10,
                near: Some((15, 25)),
            }
        );
    }


}
