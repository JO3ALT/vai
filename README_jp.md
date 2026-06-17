# VAI - Vim AI Assistant

[English README](README.md)

VAI は、Vim で選択したコード範囲をローカルの OpenAI 互換 LLM サーバーへ送るための小さな CLI です。編集主体は Vim のままにして、説明、レビュー、正しさの検討、局所的なリファクタリングだけをモデルに任せます。

## 機能

- `explain`: 選択範囲のコードを簡潔に説明します。
- `review`: バグ、危険な挙動、仕様とのズレ、保守性の問題を指摘します。
- `proof`: 正しさ、前提条件、不変条件、境界条件、停止性、反例を検討します。
- `refactor`: モデルに置換後コードを生成させ、ローカルで unified diff を作り、Vim 連携で選択範囲を置き換えます。

## 必要なもの

- Rust toolchain
- Vim
- `patch` と `diff`
- `llama-server`、vLLM、LM Studio、独自ブリッジなどの OpenAI 互換 chat completions エンドポイント

デフォルトの接続先:

```sh
http://127.0.0.1:8080/v1/chat/completions
```

## ビルド

```sh
cargo build --release
mkdir -p ~/bin
cp target/release/vai ~/bin/vai
```

## 設定

VAI の設定は環境変数で行います。設定ファイルは読み込みません。

```sh
export VAI_URL=http://127.0.0.1:8080/v1/chat/completions
export VAI_MODEL=local-model
```

`VAI_URL` を指定しない場合は `http://127.0.0.1:8080/v1/chat/completions`、`VAI_MODEL` を指定しない場合は `local-model` を使います。

## Vim 設定

`.vimrc.vai` の内容を `~/.vimrc` に追加してください。

Vim 側ではマーク `x` と `z` で対象範囲を指定します。

```vim
mx
" 範囲の終点へ移動
mz
:Review
```

利用できる Vim コマンド:

- `:Explain`
- `:Review`
- `:Proof`
- `:Refactor`

`:Refactor` は元ファイルを `現在のファイル名.bak` に保存し、選択範囲を置き換え、元ファイルへ書き戻して `:edit!` で再読み込みします。

## コマンドラインでの使い方

```sh
cat src/main.rs | vai explain
cat src/main.rs | vai review
cat src/main.rs | vai proof
cat src/main.rs | vai refactor
```

`refactor` は unified diff patch を出力します。Vim 連携では、その patch を選択範囲に適用して元ファイルへ書き戻します。

## モードの使い分け

- `Explain`: コードの意味を知りたいとき。
- `Review`: 実装上の問題やリスクを見つけたいとき。
- `Proof`: 正しさ、前提条件、不変条件、境界条件、停止性を検討したいとき。
- `Refactor`: 選択したコードを実際に書き換えたいとき。

