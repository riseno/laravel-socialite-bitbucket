# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.0] - 2026-12-27

### Changed
- Supports laravel-rust 0.7.0 (`=0.7.0`). No API changes; nothing else was forced.

### Upgrading
- Use `laravel-socialite-bitbucket = "0.3"` on laravel-rust 0.5.

## [0.3.0] - 2026-12-23

### Changed
- Supports laravel-rust 0.5.0 (`=0.5.0`). No API changes; nothing else was forced.

### Upgrading
- Use `laravel-socialite-bitbucket = "0.2"` on laravel-rust 0.4.

## [0.2.0] - 2026-12-20

### Added
- Added the packages.atomesh.io page as the crate's homepage on crates.io.

### Changed
- Supports laravel-rust 0.4.0 (`=0.4.0`). No API changes; nothing else was forced.

### Upgrading
- Use `laravel-socialite-bitbucket = "0.1"` on laravel-rust 0.3.
- Remember-me cookies from laravel-rust 0.3 have no expiry date, so users remembered with `auth.login(&user).remember(true)` sign in again once their sessions expire.

## [0.1.1] - 2026-12-10

### Changed
- Reorganized the source into folders and rewrote the README; no API changes.

## [0.1.0] - 2026-12-09

First release: Bitbucket Cloud sign-in for `laravel-rust` 0.3.0.

[Unreleased]: https://github.com/riseno/laravel-socialite-bitbucket/compare/v0.4.0...HEAD
[0.4.0]: https://github.com/riseno/laravel-socialite-bitbucket/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/riseno/laravel-socialite-bitbucket/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/riseno/laravel-socialite-bitbucket/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/riseno/laravel-socialite-bitbucket/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/riseno/laravel-socialite-bitbucket/releases/tag/v0.1.0
