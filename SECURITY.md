# Security

Please report anything that could open the gate, show somebody's pictures or harm a PC privately through **Security > Report a vulnerability** on the repository's page, not in a public issue.

## What protects you

- **The devices are off, not only forbidden.** A closed gate means that Windows itself has switched them off, also after a restart.
- **Two parts.** The window has no special rights. A small service holds the gate and knows four orders: say how it stands, close, open, give everything back. It lies in Program Files, where only administrators can change it.
- **Opening needs an administrator's yes** on Windows' protected screen. The service asks Windows whether that yes was given. It doesn't believe whoever asks.
- **Closing needs nobody's yes**, and there are two ways to do it, so that no other program can stand in front of the one.
- **What was on before is written down first.** Only what Sekisho switched off is switched on again, also after a crash, an update or uninstalling.
- **It never goes online.** Updates come through Seikatsu, and only with the suite's signature.
- **Locked pictures:** each file has a key of its own, locked with the public half of your key (ECDH P-256, HKDF, AES-256-GCM). Only your password or your recovery key opens the secret half (Argon2id, a quarter of a gigabyte for each guess). Nothing readable is written to the drive in between.
- **A QR code is only shown.** Its words are cleaned of hidden signs, never opened and never kept.

## What doesn't

- **While the gate is open, every program of yours may use the camera or the microphone.** Sekisho shows who does, as far as Windows says it.
- **Programs with administrator rights** can do anything, this included. Known tricks get such rights without a question when Windows' user account control stands at its usual setting. "Always notify" makes that harder.
- **A headset** has its speakers on the same device, so only its microphone's part is switched off, and the sound service is started again so that nobody goes on listening. That was tested with made-up devices only. A program that reads the sound straight from the driver may not be stopped by it.
- **While your locked pictures are open**, a program that runs as you can read Sekisho's memory. Windows may also write parts of the memory to the drive, for its page file, for sleep or after a crash. An encrypted drive helps.
- **Whoever can write to the folder of the locked pictures** can delete them, put files there or change the order of the folders. They can't read or change a picture without that being noticed.
- **A key file that was swapped** is noticed when you open the pictures the next time. Until then new ones may be locked with somebody else's key.
- **A lost password and a lost recovery key** can't be replaced by anybody.
