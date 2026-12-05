# PBI: make install-gui で .app を ~/Applications へ入れる

## ユーザーストーリー
macOS で saniwalens をソースから使う開発者として、GUI を入れるとき
`make install-gui` 一発で組立済みの `dist/saniwalens.app` を
`~/Applications` に置いてほしい。なぜなら、Releases を使わない場合の
「組立は `make app`、後は手動でコピー」という最後の 1 手は、手順が
ドキュメントからシェルに移るだけで摩擦になるから。

## 背景（2026-12-04 の Slice 1 完了直後のユーザー指摘より）
- Slice 1（pbi/2026-12-04-01）は `make app` までを範囲にした。GUI の
  「インストール」は README の手動手順（Releases の zip を展開、または
  `dist/saniwalens.app` を手で /Applications へ）のままだった
- 既存の `install` / `uninstall` は CLI バイナリ専用（`DESTDIR`
  ステージング付き）。spec gui.md の決定（既存ターゲットの意味を変えない、
  Linux CI はコアのみ）を守るため、GUI は**追加ターゲット**として分離する

## BDD受け入れシナリオ

```gherkin
Scenario: macOS で install-gui が .app をステージ先へ置く
  Given macOS 上で dist/saniwalens.app が組立できる
  When DESTDIR=<stage> を付けて make install-gui を実行する
  Then <stage>$(APPDIR)/saniwalens.app が実行可能なバンドルとして存在する
  And Contents/MacOS/saniwalens が Mach-O 実行可能ファイルである

Scenario: uninstall-gui が対称に消す
  Given install-gui で置いたバンドルがある
  When 同じ DESTDIR と APPDIR で make uninstall-gui を実行する
  Then バンドルは存在しない
  When もう一度 make uninstall-gui を実行する
  Then エラーではなく「ない」旨の通知で終了する

Scenario: 非 macOS では明示 skip する
  Given 実行環境が Darwin ではない
  When make install-gui を実行する
  Then 理由を 1 行標準出力に書いて exit 0 である
  And .app の組立（build-macos-app.sh）を起動しない
```

## 受け入れ基準
- [x] `scripts/install-gui.sh`（`install` / `uninstall` の 2 モード、
  `APPDIR` 既定 `$HOME/Applications` と `DESTDIR` を既存 `install` と同型で
  受け取る、非 Darwin は明示 skip + exit 0、バンドル複製は `ditto`）がある
- [x] Makefile に `install-gui` / `uninstall-gui` を追加する。既存ターゲット
  （`install` / `uninstall` / `check` / `test` 含む）の意味は不変。
  `make help` に 2 ターゲットが載る
- [x] justfile に同語彙の 2 レシピを追加する（既存レシピ無変更）
- [x] `e2e-gui.sh` に check 8（staged install → 実行バンドル検証 →
  uninstall → 消失検証の round-trip）を追加する
- [x] README.md / README.ja.md の GUI 節のソースビルドの段落に
  `make install-gui` / `make uninstall-gui` を追記する（ja は CP932 内）
- [x] `make help` と `just --list`（just があれば。無ければ静的照合）で
  新ターゲットが見える

## テスト戦略（t_wadaスタイル）

### E2Eテスト
- `e2e-gui.sh` の check 8 が回帰ゲート: 実物の組立 → `ditto` →
  Mach-O 検証 → uninstall → 消失検証を毎回走らせる

### 統合テスト
- なし（make ターゲットのテストハーネスはない。check 8 が統合相当）

### 単体テスト
- なし（シェルスクリプト。`bash -n` で構文検査）

## 実装アプローチ
- **Red-Green-Refactor**: red は「check 8 が無い」ことそのものでは退化が
  示せないため、実装後に e2e-gui.sh 全緑（8/8）をゲートとする。ロジックは
  小さいので round-trip テストを先に書く形で足場を固めてから本体を通す
- ロジックは 1 本のスクリプトに置き、Makefile / justfile は呼び出しだけに
  する（2 か所での重複を避ける）

## 見積もり
1

## 技術的考慮事項
- `install-gui` は make の依存で `app` を呼ばない。Linux で
  `build-macos-app.sh` が起動すると GUI クレートのビルド（WebKitGTK 要求）
  に落ちるため、Darwin ガードの**後**で組立する（skip が組立より先）
- `ditto` はバンドルのメタデータ（Finder フラグ、xattr）を保つ。
  `cp -R` はこの種の属性を落とすことがあるため使わない
- `APPDIR` の上書きは `make install-gui APPDIR=/Applications` の形
  （`DESTDIR` はその先頭に付くステージングルート。既存 `install` と同型）
- 非 Darwin の skip 文は e2e-gui.sh の既存 skip と同じ書式に揃える
- スクリプトのコメントは ASCII（CP932 規約は docs を対象とするが、
  範囲外文字を新規に持ち込まない）

## 実装者向け注記

### 現状コードの確認
（着手前に必ず実行すること）
```bash
sed -n '43,48p' Makefile          # install / uninstall の現行形
tail -6 justfile                   # Task 4 追加レシピの書式（4 スペース字下げ）
sed -n '30,40p' scripts/e2e-gui.sh # skip 文の既存書式
```

### 実装手順
1. `scripts/install-gui.sh` を書く（usage は install / uninstall の 2 値。
   `set -euo pipefail`、repo ルート基準、環境変数 `APPDIR` / `DESTDIR`）
2. e2e-gui.sh: ヘッダの検証一覧に 8 行目を足し、既存 7 行の分母を 7 → 8 に
   更新し、check 8 を末尾に追加する
3. Makefile: 変数節に `APPDIR`、ヘッダ例に 1 行、`.PHONY` とターゲット本体
   （`uninstall` の直後に配置、レシピは環境変数を明示渡し）
4. justfile: 末尾に 2 レシピ
5. README.md / README.ja.md の「From source / ソースからは」段落に追記
6. 検証（下記）を全て通してからコミット

### 検証
```bash
bash -n scripts/install-gui.sh scripts/e2e-gui.sh
make help                         # install-gui / uninstall-gui が載る
./scripts/e2e-gui.sh              # 8/8 全緑（check 8 が新経路を実走）
make install-gui DESTDIR=$(mktemp -d)/pkg && make uninstall-gui DESTDIR=...  # 手順どおりの往復
```
