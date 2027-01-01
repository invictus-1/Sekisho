![Sekisho 関所: the gate for your camera and microphone, and a camera app, for Windows](docs/banner.png)

# 関所 Sekisho

**Your camera and microphone are switched off until you open the gate. And when you do, there is a good camera behind it.** A free program for 64-bit Windows 10 and 11, in place of Windows' own Camera app. It never goes online.

A *sekisho* (関所) was a checkpoint on the old highways of Japan: nobody passed without being seen. Sekisho is part of the free 生活 (Seikatsu) Suite.

![The camera page with a letter on a table, found and framed](docs/camera.png)

## The gate

- **Off means off.** Sekisho switches the devices themselves off in Windows, every camera and every microphone. Then no program finds one, whatever its permissions say.
- **Only you can open it.** Opening asks on Windows' own protected screen, where no ordinary program can click for you. Closing never asks.
- **For as long as you say**, from five minutes to twelve hours, for a video call, voice only or the camera only. Then it closes by itself. It also closes when the PC goes to sleep.
- **You see who uses them**, while it happens and later in a history that stays on your PC. A program you don't know is pointed out, or ends the whole opening at once if you want that.
- **It stays closed** after a restart, after a crash and while Sekisho isn't running. A small Windows service holds it, in a folder that only administrators can change.

![The gate page, with a call going on](docs/gate.png)

## The camera

- **Photos, video with sound, bursts and time-lapse**, with light, shutter, focus, white balance and zoom by hand, as far as your camera has them.
- **Documents.** Lay a sheet on something darker. Sekisho finds its four corners and saves it straight, in its real shape.
- **QR codes** are shown as words and never opened. You decide what to do with an address.
- **Locked pictures.** With a password of your choice, new pictures and videos reach the drive only encrypted. Taking one never asks for the password, looking at them does. Folders, a player and moving many at once are built in.
- **Seven languages**: English, German, Spanish, Russian, Chinese, Japanese and Korean. Dark and light. Everything works with the keyboard and with a screen reader.

| Locked pictures | A code, only shown |
|---|---|
| ![A list of locked pictures with folders](docs/pictures.png) | ![A QR code on a card, its address beside it](docs/code.png) |

## Before you install it

- **While the gate is closed, signing in with your face doesn't work.** Use a PIN or a password. Windows Hello with a finger isn't touched.
- **A headset or a webcam with a microphone goes off in part only.** If speakers are on the same device, they stay on.
- **Things that record what the PC plays**, such as "Stereo Mix", count as microphones and go off too.

## If you ever need them back without Sekisho

Uninstalling switches everything on again and checks that it worked. Without Sekisho, run **Give everything back.cmd** in `C:\Program Files\Sekisho` as administrator. By hand: Device Manager, right-click the camera or the microphone, **Enable device**. Only what Sekisho itself switched off is switched on again.

## What it can't do

No program can promise that nobody ever looks. Sekisho can't help in these cases:

- **While the gate is open**, any program may use the camera or the microphone, not only the one you meant. You see it, and you can close.
- **Somebody with administrator rights on your PC** can switch the devices on again. Sekisho notices, switches them off and tells you, but doesn't stop such a program.
- **Windows' question can be fooled** by known tricks at its usual setting. The setting "Always notify" makes them harder.
- **A camera with a switch or a lid of its own** is still the best there is. Use both.

[Security](SECURITY.md) has the details, also about the locked pictures.

## Installing

Take `Sekisho-Setup-….exe` from the [newest release](https://github.com/invictus-1/Sekisho/releases/latest). Windows asks for an administrator, because only an administrator may switch devices off. So far it was tested on Windows 11 only.

The setup isn't signed with a paid certificate, so Windows may warn you. Choose **More info**, then **Run anyway**. The `.sig` beside it is made with the suite's key. Sekisho itself never looks for updates, because it never goes online. [Seikatsu](https://github.com/invictus-1/Seikatsu), the suite's hub, can do that, and takes only setups with that signature.

## Privacy

Nothing is counted, sent or collected. There is no code for the internet in Sekisho. It reads the clipboard only when you paste. A list of problems stays on your PC in fixed words and numbers, without names of files, programs or devices. You can read it, copy it, delete it or switch it off.

## Building it

Install Rust for `x86_64-pc-windows-msvc` and the Visual Studio C++ Build Tools with the Windows SDK. Then, in PowerShell 7:

```powershell
cargo fetch --locked
cargo fetch --locked --manifest-path window/Cargo.toml
pwsh setup.ps1
```

`dist` then holds the setup, which is also the program itself. `cargo test --locked` here and in `window` runs the tests, which touch no device. The scripts in `tests` do, so they refuse to run anywhere but in Windows Sandbox.

## Licence

Sekisho is free software under the [GNU General Public License, version 3](LICENSE), with [additional terms](ADDITIONAL-TERMS.md): you may use, study, change and share it, but not pass it off as your own. It comes without any warranty. [The parts of others](window/licenses/THIRD-PARTY.txt) keep their own licences, and Settings has a button that shows them all.
