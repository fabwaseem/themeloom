# Install Themeloom

Download files only from the [Releases page](https://github.com/fabwaseem/themeloom/releases). The installers are not signed, because signing certificates cost money each year. Your system will warn you, and the warning is correct: it cannot tell who made the file. Check the file first.

## Check the file

Each release has a `SHA256SUMS.txt`. Calculate the checksum of your download and compare it with the line for the same file name.

Windows, in PowerShell:

```powershell
Get-FileHash .\Themeloom_0.1.0_x64-setup.exe
```

macOS, in Terminal:

```sh
shasum -a 256 Themeloom_0.1.0_aarch64.dmg
```

Linux:

```sh
sha256sum --check --ignore-missing SHA256SUMS.txt
```

If the values differ, delete the file and do not open it.

## Windows 10 and 11

1. Open `Themeloom_…_x64-setup.exe`.
2. Windows SmartScreen says **Windows protected your PC**. Choose **More info**, then **Run anyway**.
3. Follow the installer. It installs for your account only and needs no administrator rights.

Themeloom uses Microsoft WebView2, which Windows 11 has. On a Windows 10 computer without it, the installer downloads it from Microsoft.

To remove the app, use Settings, Apps. Your projects stay in the [data folder](PRIVACY.md#where-your-data-is).

## macOS 13 or later

Built and started by machine, not tried by a person.

1. There is a file for Macs with an Apple chip. On an Intel Mac, build from source.
2. Open the `.dmg` and drag Themeloom to Applications.
3. Open it. macOS says that it cannot check the app for malicious software. Close the message.
4. Go to System Settings, Privacy & Security, scroll to the message about Themeloom and choose **Open Anyway**.

You need steps 3 and 4 once for each version. When you save an API key, macOS may ask whether Themeloom can use your keychain.

## Linux, 64 bit

Built and started by machine, not tried by a person.

**AppImage**

```sh
chmod +x Themeloom_0.1.0_amd64.AppImage
./Themeloom_0.1.0_amd64.AppImage
```

**Debian and Ubuntu**

```sh
sudo apt install ./Themeloom_0.1.0_amd64.deb
```

**Fedora**

```sh
sudo dnf install ./Themeloom-0.1.0-1.x86_64.rpm
```

To play recordings, the `.deb` and `.rpm` need the GStreamer plugins for your files, usually `gstreamer1.0-plugins-good` and `gstreamer1.0-libav` on Ubuntu. To store an API key you need a keyring such as GNOME Keyring or KWallet.

## Updates

Themeloom does not look for updates. Choose **Watch**, **Custom**, **Releases** on GitHub to hear about new versions. Install a new version over the old one; your projects stay.
