# VAI - Vim AI Assistant

[日本語版 README](README_jp.md)

VAI is a small Vim-oriented CLI for sending a selected code range to a local OpenAI-compatible LLM server. It keeps Vim as the editor and uses the model only for focused assistance: explanation, review, proof-oriented reasoning, and local refactoring.

## Features

- `explain`: explain the selected code briefly.
- `review`: point out bugs, risky behavior, specification mismatches, and maintainability issues.
- `proof`: examine correctness, assumptions, invariants, boundary cases, termination, and possible counterexamples.
- `refactor`: ask the model for replacement code, generate a local unified diff, and let the Vim integration replace the selected range.

## Requirements

- Rust toolchain
- Vim
- `patch` and `diff`
- An OpenAI-compatible chat completions endpoint, such as `llama-server`, vLLM, LM Studio, or a custom local bridge

The default endpoint is:

```sh
http://127.0.0.1:8080/v1/chat/completions
```

## Build

```sh
cargo build --release
mkdir -p ~/bin
cp target/release/vai ~/bin/vai
```

## Configuration

VAI is configured with environment variables. It does not read a configuration file.

```sh
export VAI_URL=http://127.0.0.1:8080/v1/chat/completions
export VAI_MODEL=local-model
```

If `VAI_URL` is not set, VAI uses `http://127.0.0.1:8080/v1/chat/completions`. If `VAI_MODEL` is not set, VAI uses `local-model`.

## Vim Setup

Copy the contents of `.vimrc.vai` into your `~/.vimrc`.

The commands use marks `x` and `z`:

```vim
mx
" move to the end of the range
mz
:Review
```

Available Vim commands:

- `:Explain`
- `:Review`
- `:Proof`
- `:Refactor`

`:Refactor` writes a backup to `current-file.bak`, replaces the selected range, writes the current file, and reloads it with `:edit!`.

## Command Line Usage

```sh
cat src/main.rs | vai explain
cat src/main.rs | vai review
cat src/main.rs | vai proof
cat src/main.rs | vai refactor
```

`refactor` emits a unified diff patch. The Vim integration applies that patch to the selected range and writes the result back to the original file.

## Mode Guide

- Use `Explain` when you only want to understand what the code does.
- Use `Review` when you want implementation issues and risks.
- Use `Proof` when you want to reason about correctness, assumptions, invariants, boundary cases, and termination.
- Use `Refactor` when you want to rewrite the selected code.

