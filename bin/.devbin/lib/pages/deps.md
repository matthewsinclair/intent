    bin/devbin deps <option>
    bin/devbin deps all

Fetch the dependencies that the project's lock files name, so a driver that builds and tests through `bin/devbin` does not call the language's own tool. An option is offered when `project.languages` declares its language.

    elixir    mix deps.get --check-locked, what mix.lock names
    rust      cargo fetch --locked, what Cargo.lock names
    all       every active option in one pass

Each option is a sealed gate, as a `test` or `check` option is: it writes `tmp/deps/<stamp>.<SUFFIX>.out` and `.errors` under the project root, prints `verdict: <path>`, and prints a seal line for a program to read. It counts no tests, so its seal line's counts are null. `bin/devbin help test` gives the seal line's fields.

## The lock file stays as it is

A fetch never changes a lock file. Each option asks its tool to fail where the lock would change, so a run fetches what the project pinned and nothing newer, and a lock that no longer matches the project's manifest is a red, with the tool's own words in the seal. A person who adds a dependency runs the language's own tool, eg `mix deps.get` or `cargo update`, which writes the lock file on purpose.

A fetch reaches the network, as its tool does. On a host with no network it fails, and that is its true verdict. The dependencies go where the language's own tool puts them: `deps/` for mix, and cargo's own home for cargo.

A project that fetches another way overrides an option's line in its config, as for any option: `commands.deps.options.<option>.run`.
