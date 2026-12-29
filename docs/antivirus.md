# The antivirus and the releases

Some antivirus programs say that the Linux AppImage of a release is a
trojan. This page says what the file is, what we checked, and what to do
about it.

## What happened

The release 0.1.6 of 26 December 2026 was sent to VirusTotal. The
AppImage, the file for Linux that unpacks itself, came back with one
detection:

| Engine | Verdict |
|---|---|
| Microsoft Defender (static machine learning) | Trojan:Script/Wacatac.C!ml |
| the other sixty engines | nothing |

The digest of the file that was scanned is
e1e92a1c1d37581e64b40f41f39105c52c2dcf9fd79b7bbe0f087d51fb1b5d7b: it is
the AppImage of our release, and only that one.

The AppImage of the release 0.1.17 of 29 December 2026 (sha256
73c87911f7c708e7da3b48e32bbd0af29e3e9738e7c7cd68156363214375a6c1,
8,877,248 bytes) was sent to VirusTotal too and came back with two
detections: Microsoft Defender, again Trojan:Script/Wacatac.C!ml, and
Acronis (Static ML). The other engines mark nothing.

## What the file is

The AppImage is built by the workflow of the release: it is the runtime
of appimagetool and a squashfs with the folder of the game inside.

| Inside | What it is |
|---|---|
| `AppRun` | three lines of shell that start the launcher |
| `usr/bin/s3-launcher` | the launcher of this project, written in Rust |
| the six documents | README, LICENSE, CREDITS, PRIVACY, LEGAL and `recomplauncher.json` |
| the icon and the `.desktop` | the picture of the icon and the entry of the menu |

No file of the game is in it: the game is never shipped, and the
launcher only reads the copy of the player.

## What we checked

Seven files of the releases were looked at on VirusTotal, and the verdict
of Microsoft was read on each of them:

| File | Microsoft | the other engines |
|---|---|---|
| AppImage 0.1.6 | Trojan:Script/Wacatac.C!ml | nothing |
| AppImage 0.1.7 | Trojan:Script/Wacatac.C!ml | nothing |
| AppImage 0.1.17 | Trojan:Script/Wacatac.C!ml | Acronis (Static ML), nothing else |
| the launcher alone of 0.1.7 | Undetected | nothing |
| tarball 0.1.6 | Undetected | nothing |
| zip for Windows 0.1.6 | Undetected | nothing |
| AppImage 0.1.4 | Undetected | nothing |
| AppImage 0.1.3 | Undetected | nothing |

The checks say three things.

The launcher alone is not marked: the file that was sent is the ELF of
the launcher taken out of the AppImage of 0.1.7, and nobody marks it.

The container alone is not marked either: the AppImage of 0.1.4 and the
AppImage of 0.1.3 are built in the same way (the runtime of appimagetool
is the same byte for byte, the `AppRun` script is the same, the icon is
the same) and they are not marked.

So what is marked is the AppImage of the release that carries our
launcher. The only thing that the payload of 0.1.6 and of 0.1.7 has and
the payload of 0.1.4 does not have is the decoder of the OGG music, that
the launcher gained for the music of the game.

The symbols are not the reason: the launcher of 0.1.7 is built without
them and is smaller than the one of 0.1.4 (26,036,120 bytes against
30,895,632), and the AppImage of 0.1.7 is smaller than the one of 0.1.4
too (9,946,304 bytes against 10,544,320), and it is still marked.

## The digests of the release 0.1.6

| File | sha256 |
|---|---|
| the-settlers-3-recomp-0.1.6-Windows-x64.zip | 6c5891962c0a6a4eff87c1b18bf958125c4a228430f689e35005339156259e35 |
| the-settlers-3-recomp-0.1.6-Linux-x64.tar.gz | ecca856e75916f22b524b7d45f52f87dd235a80aace38be2ccc5869ad9cf151d |
| the-settlers-3-recomp-0.1.6-Linux-x64.AppImage | e1e92a1c1d37581e64b40f41f39105c52c2dcf9fd79b7bbe0f087d51fb1b5d7b |

## The digests of the release 0.1.7

| File | sha256 |
|---|---|
| the-settlers-3-recomp-0.1.7-Windows-x64.zip | a47b158f0d8f7628d28b2f37d349ed55e7eec8a51e712e4b41efeb70f127139b |
| the-settlers-3-recomp-0.1.7-Linux-x64.tar.gz | 9c6a4892baa57cb062ac972ae35ed16b79da4f9aa1e0dc469190b0b4b1ed84fd |
| the-settlers-3-recomp-0.1.7-Linux-x64.AppImage | d0a13f054f67bf168bf11964bedfac64f16c23a03277cd2f8edfd96bf9657af7 |

## The digests of the release 0.1.17

| File | sha256 |
|---|---|
| the-settlers-3-recomp-0.1.17-Windows-x64.zip | 9f1999b82aa511dfd3c45557dacd617cf818211f7825c3e1753c0cd7a5aedd32 |
| the-settlers-3-recomp-0.1.17-Linux-x64.tar.gz | 3a46c623919cb7efc2b76851f30fe1d7dbfc7b0ad71873692fe0e235b09d2ac7 |
| the-settlers-3-recomp-0.1.17-Linux-x64.AppImage | 73c87911f7c708e7da3b48e32bbd0af29e3e9738e7c7cd68156363214375a6c1 |

Every release carries the same digests in the file of the checksums. To
check the file of your machine:

```
sha256sum the-settlers-3-recomp-0.1.7-Linux-x64.AppImage
```

## What to do

1. Take the tarball if the antivirus stops the AppImage: it has the same
   launcher and nothing that unpacks itself.
2. Check the digest of the file against the checksums of the release
   before you run it.
3. Report the false positive. Microsoft takes the files that its machine
   learning marks by mistake in the portal of the Defender Security
   Intelligence (https://www.microsoft.com/en-us/wddysubmission/), and
   Acronis, the engine that wrote the verdict, has its own form
   (https://www.acronis.com/en/support). The text to send is this: the
   file is the AppImage of the release 0.1.6 of the open source project
   Trivarda, it is built by the workflow of the repository
   github.com/pietrondo/trivarda, it holds the launcher of that project
   and no file of the game, the same launcher alone is not marked, the
   tarball and the zip for Windows of the same release are not marked,
   and the AppImage of the release 0.1.4, built in the same way, is not
   marked either.

## What we changed

The launcher is now built without the symbols (`strip = "symbols"` in
Cargo.toml). The binary of the launcher goes from 31,152,136 bytes to
26,036,120 bytes and the AppImage from 10,663,104 bytes to 9,946,304:
the file of the release is smaller and plainer. That is all the strip
does: the AppImage of 0.1.7 is marked as the AppImage of 0.1.6 was.

The release 0.1.17 is smaller still (the AppImage is 8,877,248 bytes)
and the markers moved a little: Microsoft still marks it and Acronis
(Static ML) does now. The launcher alone and the tarball of the same
release are not marked, so the advice below stands.

The verdict is not ours to change: it belongs to Microsoft, and what
moves it is the report of the false positive, not the code. The tarball
is the way out for the players who cannot wait.
