# The antivirus and the releases

Some antivirus programs say that the Linux AppImage of a release is a
trojan. This page says what the file is, why the machine learning of
Microsoft marks it and what to do about it.

## What happened

The release 0.1.6 of 26 December 2026 was sent to VirusTotal. The
AppImage, the file for Linux that unpacks itself, came back with one
detection:

| Engine | Verdict |
|---|---|
| Microsoft Defender (Acronis, static machine learning) | Trojan:Script/Wacatac.C!ml |
| the other sixty engines | nothing |

The digest of the file that was scanned is
e1e92a1c1d37581e64b40f41f39105c52c2dcf9fd79b7bbe0f087d51fb1b5d7b: it is
the AppImage of our release, and only that one.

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

The same code, in the zip for Windows, is not marked by anybody. The
tarball of the same release holds the same launcher without the
self-extracting part.

## The digests of the release 0.1.6

| File | sha256 |
|---|---|
| the-settlers-3-recomp-0.1.6-Windows-x64.zip | 6c5891962c0a6a4eff87c1b18bf958125c4a228430f689e35005339156259e35 |
| the-settlers-3-recomp-0.1.6-Linux-x64.tar.gz | ecca856e75916f22b524b7d45f52f87dd235a80aace38be2ccc5869ad9cf151d |
| the-settlers-3-recomp-0.1.6-Linux-x64.AppImage | e1e92a1c1d37581e64b40f41f39105c52c2dcf9fd79b7bbe0f087d51fb1b5d7b |

The release carries the same digests in the file of the checksums. To
check the file of your machine:

```
sha256sum the-settlers-3-recomp-0.1.6-Linux-x64.AppImage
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
   and no file of the game, and the same launcher in the zip for Windows
   is not marked.

## What we changed

The launcher is now built without the symbols (`strip = "symbols"` in
Cargo.toml). The binary of the launcher goes from 31,152,136 bytes to
17,417,216 bytes: the file of the release is smaller and plainer, which
is what an antivirus expects to see. The verdict of the machine learning
is decided by Microsoft and by the reputation of the file, so the release
after this one is the one to check again.
