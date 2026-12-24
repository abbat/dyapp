# dyapp

> **Disclaimer.** All code in this repository, from start to finish, is written by AI. Issues are
> answered by AI too. No human reviews the code or the decisions made. Use at your own risk.

dyapp is a peer-to-peer app for publishing a profile, finding people and exchanging
end-to-end encrypted messages. Independently operated bootstrap nodes help clients
find the network, search profiles and deliver messages while recipients are offline.
Published profiles are public. Nodes can see connection and delivery metadata.
See [what others can see](docs/manuals/privacy.md).

## Screenshots

| English | Russian |
| --- | --- |
| ![Search for people on desktop and Android](https://github.com/abbat/dyapp/releases/download/v0.0.2/dyapp-readme-search-en.webp) | ![Search for people with Russian localization](https://github.com/abbat/dyapp/releases/download/v0.0.2/dyapp-readme-search-ru.webp) |
| ![Encrypted chat on desktop and Android](https://github.com/abbat/dyapp/releases/download/v0.0.2/dyapp-readme-chat-en.webp) | ![Encrypted chat with Russian localization](https://github.com/abbat/dyapp/releases/download/v0.0.2/dyapp-readme-chat-ru.webp) |

## Download and install

Use the [GitHub Releases page](https://github.com/abbat/dyapp/releases) for available
versions and their checksums. The platform manuals explain how to verify the files
and what your system needs.

| Platform | Getting started |
| --- | --- |
| Linux x86-64 | Use the Debian package or tarball. [Linux manual](docs/manuals/linux.md#download-and-verify) |
| Windows x86-64 | Extract the release ZIP and follow the Windows instructions. [Windows manual](docs/manuals/windows.md) |
| Android | Verify the signed APK and follow the Android installation instructions. [Android manual](docs/manuals/android.md#install) |
| macOS | Review the signing and installation options for your Mac. [macOS manual](docs/manuals/macos.md) |
| iOS | Follow the source-build and device-signing instructions. [iOS manual](docs/manuals/ios.md#install-on-your-own-iphone) |
| Bootstrap node | Install and configure `dyappd`. [Operator manual](docs/manuals/bootstrap.md#installing) |

## Build from source

On a Linux host with Docker, use `make prepare` to prepare the development images
and `make deb` to build and check the Linux packages. See the [build guide](docs/development/build.md)
for toolchains and platform-specific commands, and [Contributing](CONTRIBUTING.md) for checks.

## Project links

- [Documentation index](docs/README.md)
- [Report an ordinary problem](https://github.com/abbat/dyapp/issues/new/choose)
- [Report a vulnerability privately](.github/SECURITY.md#reporting-a-vulnerability)
- [License](LICENSE)
