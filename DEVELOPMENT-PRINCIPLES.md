# Shared Development Principles

## Architecture

- Develop modular, independent and reusable components.
- Maintain one implementation of genuinely shared functionality.
- Shared libraries must not depend on consuming applications.
- Avoid circular dependencies and unnecessary abstractions.
- Minimize dependencies and resource consumption.

## Compatibility

- Design for Linux, Windows and macOS.
- Support both X11 and Wayland where applicable.
- Do not require a particular desktop environment, window
  manager, compositor or terminal emulator.
- Isolate platform-specific code behind explicit interfaces.
- Keep Android compatibility possible where appropriate.

## Application independence

- Preserve approved application-specific behavior.
- Express differences through explicit policies and options.
- Do not read application-specific configuration from libraries.
- Develop, test and version shared libraries independently.
- Applications must control their dependency updates.

## Development workflow

- Keep application development independent of refactoring.
- Extract shared components incrementally.
- Preserve existing behavior with regression tests.
- Do not introduce speculative features or unnecessary crates.
- Do not block application releases on incomplete refactoring.
- Review licensing before publishing shared source code.
