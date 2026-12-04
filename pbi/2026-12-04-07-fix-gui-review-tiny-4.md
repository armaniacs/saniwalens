# PBI: code-review 指摘 4 点の tiny 修正（install-gui 硬化 + CI bash-n + release 未実証の明示 + CSP 理由記録）

## ユーザーストーリー

saniwalens を保守する開発者として、PR #48 の code-review で出た
新規指摘 4 点（S1 / S2 / S3 / S6）を小さく潰したい。なぜなら、
いずれも単独では PBI 化のコストに見合わないが、放置すると
破壊操作の危険（S1）・CI の死角（S2）・初回タグでの初失敗（S3）・
設計意図の風化（S6）につながるから。

## 優先度

- 順位: 07 / 2026-12-04 起点の新規（03-05 の後続スライスより先に潰す）
- RICE スコア: 3.6（Reach=2 / Impact=1 / Confidence=90% / Effort=0.5）
- 根拠: 変更は 4 か所の小修正で Effort は最小。S1 は破壊操作の
  安全弁、S2 / S3 は CI / リリースの穴埋め、S6 は 1 行記録。
  いずれも単体では小さいが束ねるとゲートの完全性が上がる
- 依存: なし（Slice 1 着地済み。03-05 とは独立に着手できる）

## 背景

- 発生源: PR #48（tauri-gui-slice1）への code-review（2026-12-04）。
  Critical なしの Approve だが Suggestions 6 件のうち S4（g1）と
  S5（g8）は tiny-fix lane に棚載済みのため本 PBI の範囲外。
  残る S1 / S2 / S3 / S6 を本 PBI で束ねる
- S1: `scripts/install-gui.sh` の `APPDIR=""` 空文字明示で
  `DEST="/saniwalens.app"` となり、`mkdir -p ""` の失敗より先に
  `rm -rf "$DEST"` が走る
- S2: CI macOS 枝の静的ゲートが
  `bash -n scripts/build-macos-app.sh scripts/e2e-gui.sh` のみで、
  新規の `scripts/install-gui.sh` が構文検査対象に入っていない
- S3: GUI のリリース資産ジョブ（gui-macos / gui-windows）はタグ push で
  しか実行されず、今回の CI では未実証
- S6: `tauri.conf.json` の `style-src 'unsafe-inline'` は Tauri 実用上の
  妥協だが、spec gui.md に理由が未記録

## 既実装確認（2026-12-04 時点・着手前チェック済み）

- S1: `grep APPDIR scripts/install-gui.sh` で空文字検証なしを確認。
  `APPDIR="${APPDIR:-$HOME/Applications}"` のみでガードなし
- S2: `grep "bash -n" .github/workflows/ci.yml` で 2 ファイルのみを確認
- S3: `release.yml` の `on: release types: [published]` のみで、
  `workflow_dispatch` なしを確認
- S6: `grep unsafe-inline docs/specs/gui.md` で 0 件を確認
- S4 / S5 は本 PBI の範囲外（g1 / g8 として backlog 00 に棚載済み）

## BDD受け入れシナリオ

```gherkin
Scenario: APPDIR 空文字ではインストールが始まらない
  Given APPDIR="" を明示して scripts/install-gui.sh install を呼ぶ
  When 引数を検証する
  Then .app の組立や rm -rf に進まず usage 相当のエラーで exit 2 である
  And 既存の正常系（既定 ~/Applications、上書き /Applications、
    DESTDIR ステージング）の挙動は変わらない

Scenario: CI が install-gui.sh の構文を検査する
  Given .github/workflows/ci.yml の macOS 枝
  When 静的ゲートの一覧を見る
  Then bash -n の引数に scripts/install-gui.sh が含まれる

Scenario: GUI リリース経路の未実証が明示される
  Given .github/workflows/release.yml
  When GUI 資産ジョブ（gui-macos / gui-windows）を見る
  Then タグ初回で初めて走ることがコメントまたは台帳で明示される
  And workflow_dispatch による dry-run が可能か、しない判断の記録がある

Scenario: CSP の妥協理由が残る
  Given docs/specs/gui.md のセキュリティ節
  When style-src の記述を見る
  Then 'unsafe-inline' を許す理由（Tauri 実用上の要否）が 1-3 行で残る
```

## 受け入れ基準

- [ ] S1: `scripts/install-gui.sh` が `APPDIR` 空文字（および `/` 単独）を
  拒否する。拒否は組立・削除の前に exit 2 で行う。
  既存の e2e-gui.sh check 8（staged round-trip）は無退行
  （証拠: テスト名または実行結果の要約）
- [ ] S2: `ci.yml` の macOS 枝の `bash -n` 引数に
  `scripts/install-gui.sh` が追加される（証拠: diff）
- [ ] S3: `release.yml` に `workflow_dispatch` が足されるか、
  足さない場合は「初回タグで実証」の旨が台帳またはコメントに残る。
  SHA256SUMS 集約（`saniwalens-gui-*.zip` 含む）の現行形は維持する
  （証拠: diff または台帳行）
- [ ] S6: `docs/specs/gui.md` に `style-src 'unsafe-inline'` の理由が
  1-3 行で追記される（証拠: diff）
- [ ] CP932 ゲート対象（docs / pbi の ja 文字）が clean
  （証拠: スキャン結果の要約）
- [ ] `cargo test --workspace` 無退行（Rust 変更なしのため影響なしの
  確認に留める）（証拠: 実行結果の要約）

## テスト戦略（t_wadaスタイル）

### 単体テスト
- S1: シェルの異常系は自動テスト基盤がないため、異常系の手動実証
  （`APPDIR="" ./scripts/install-gui.sh install` が exit 2 で
  何も作らないこと）を報告に記録する。正常系は e2e-gui.sh check 8 が
  pin する

### 統合テスト
- S2: CI の macOS 枝が実走することで担保される。ローカルでは
  `bash -n` 3 ファイル緑を事前確認する
- S3: workflow_dispatch を足した場合は GitHub 上での dry-run 可否を
  報告に記す。足さない場合は台帳の明示をもって完了とする

### E2Eテスト
- なし（本 PBI はシェル・CI・docs の修正。e2e-gui.sh 8/8 の無退行のみ）

## 実装アプローチ

- **Outside-In**: (1) red: S1 の異常系を手で再現して危険を確認 →
  (2) ガード追加で green（異常系は exit 2、正常系は check 8 緑）→
  (3) S2 / S3 / S6 の 1 行級修正 → (4) CP932 スキャン → (5) docs 同期
- SDD で実行する場合はタスク 1 件（tiny のため分割しない）。
  タスクレビュー 1 回で閉じる

## 見積もり

1（要チームでの見積もり）

## 技術的考慮事項

- 依存関係: なし。PBI 03-05 とは独立。g1-g13 とも独立
- S1 のガード位置は Darwin 判定より前か、少なくとも `rm -rf` より前。
  `APPDIR="/"` 単独も拒否対象（`DEST="/saniwalens.app"` になるため）。
  エラー文言は既存の usage 書式（stderr + exit 2）に揃える
- S3 の workflow_dispatch 追加はタグ実行の既定を変えない範囲に留める。
  追加しない選択も可だが、その場合は「初回タグで実証」を
  backlog 00 または progress.md に 1 行残す
- S6 の追記先は spec gui.md のセキュリティ節（CSP の行の近傍）。
  Tauri の inline style 実用と `script-src 'self'` 維持の対比を書く

## 実装者向け注記

### 現状コードの確認
（着手前に必ず実行すること）
```bash
sed -n '34,45p' scripts/install-gui.sh        # APPDIR / DEST / rm -rf の順序
grep -n "bash -n" .github/workflows/ci.yml    # 現行 2 ファイル
sed -n '1,20p' .github/workflows/release.yml  # on: トリガ節
grep -n "csp\|CSP\|unsafe" docs/specs/gui.md gui/src-tauri/tauri.conf.json
```

### 実装手順
1. S1: `APPDIR` 空文字・`/` 単独の拒否ガードを追加（`rm -rf` より前）。
   異常系の exit 2 と何も作らないことを手で実証して報告に記録
2. S2: `ci.yml` の `bash -n` 引数に `scripts/install-gui.sh` を追加
3. S3: `release.yml` に `workflow_dispatch` を足すか、足さない判断を
   台帳に 1 行残す
4. S6: spec gui.md に CSP 理由を 1-3 行追記
5. CP932 スキャン（docs / pbi の ja 文字）と `bash -n` 3 ファイル緑を確認
6. e2e-gui.sh 8/8 の無退行を確認（S1 の正常系が壊れていない証拠）

### 落とし穴
- `APPDIR` の検証は `${APPDIR:-...}` の既定値代入の後で行う。
  前に置くと既定値が入る前の空を見て誤爆する
- `DESTDIR` との結合（`"$DESTDIR$APPDIR/..."`）の検証は `APPDIR` 単体で
  行い、`DESTDIR` の空は正常（既定の呼び出し形）のため拒否しない
- release.yml の `needs: [build, gui-macos, gui-windows]` と
  SHA256SUMS 集約の現行形を崩さないこと
- CP932: 新規 ja 文言に U+2014（―ダッシュ）・U+2013 を使わない。
  prose のダッシュは U+2015（―）か ASCII ハイフンに寄せる。
  新規スクリプトのコメント・メッセージは ASCII に留める

## Definition of Done

- [ ] 全 BDD シナリオが実行証拠（手動実証の記録を含む）として担保されている
- [ ] `bash -n` 3 ファイル / `e2e-gui.sh` 8/8 が緑
- [ ] コードレビュー完了（タスクレビュー 1 回で可。tiny のため全体レビューは不要）
- [ ] CP932 スキャン clean
- [ ] backlog 00 の順位表に本 PBI の行を追加し、状態を完了へ更新済み
