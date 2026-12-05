# PBI: GUI に export を移植する（web 廃止ラウンド Phase 2）

## ユーザーストーリー

解析結果を共有したい開発者として、redaction 済みバンドルを
ネイティブウィンドウから作りたい。なぜなら、web の export が消えた後も
共有手段が必要で、CLI と GUI の両方から同じものが出るべきだから。

## 優先度

- 順位: 14 / 2026-12-05 起点の新規（web 廃止ラウンド Phase 2）
- RICE スコア: 0.9（Reach=1 / Impact=2 / Confidence=85% / Effort=2）
- 根拠: PBI 11（export CLI）が正本になる前提で、GUI は薄い呼び口＋
  保存先指定に留まる。共有用途に限定（Reach=1）
- 依存: PBI 11（export CLI）の後。対応する web 経路の削除を本 PBI に同梱する

## 背景

- 発生源: web 廃止設計書（Phase 2 GUI 移植）。web 資産は
  `src/web/assets/export.js`（e2e 10-export-redaction あり）
- GUI に export UI なし（2026-12-05 時点）。保存先指定には PBI 04 の
  dialog 基盤（`dialog:allow-open`、save は未付与）を拡張する

## 既実装確認（2026-12-05 時点・着手前チェック済み）

- CLI: PBI 11 の export サブコマンド（本 PBI の前提）
- web: `export.js`＋対応 API
- GUI: `dialog:allow-open` のみ。save 権限なし

## BDD受け入れシナリオ

```gherkin
Scenario: GUI でバンドルを保存する
  Given analyze 済みのストアがある
  When export 操作で保存先を選ぶ
  Then CLI と同じ redaction バンドルが保存される

Scenario: 対応する web 経路が消える
  Given GUI の export が動く
  When 本 PBI が閉じる
  Then web の export 経路（API＋資産＋e2e の該当部）は削除済みである
```

## 受け入れ基準

- [ ] export の IPC と UI（保存先指定＋実行＋結果通知）がある。実体は
  PBI 11 と同一の lib 経路（複製なし）
- [ ] 保存先指定にネイティブダイアログを使う場合、capability は
  必要最小限（`dialog:allow-save` 等の追加は理由付き。deny 通過）
- [ ] en/ja 辞書のキー対称＋CP932 ファミリ下限の更新（証拠: web-check 計数）
- [ ] `cargo test --workspace` / `e2e-gui.sh` / `node --check` /
  `bash -n` / `cargo deny check` が全て緑（証拠: 実行結果）
- [ ] web の export 経路の削除（API＋資産＋e2e 該当部。共有部は残す）
- [ ] spec gui.md と README 両言語を現実へ同期（証拠: コミット）

## テスト戦略（t_wadaスタイル）

### 単体テスト
- IPC の出力一致（CLI バンドルとの比較）
- キャンセル不変（保存ダイアログのキャンセルで状態不変）

### 統合テスト
- `e2e-gui.sh`（plugin 構成変更時の実走担保）
- deny（権限追加時のみ。新規重複は理由付き skip）

### E2Eテスト
- `e2e-gui.sh` 維持。ブラウザ e2e は追加しない

## 実装アプローチ

- **Outside-In**: Slice 3a と同型（IPC＋pin → UI＋辞書 → CP932 →
  smoke＋docs）。PBI 04 の picker 実装を先例にする

## 見積もり

2（要チームでの見積もり）

## 技術的考慮事項

- redaction 仕様の変更は範囲外（現行準拠）
- 保存ダイアログの戻りは配列前提（PBI 04 の落とし穴と同型）

## 実装者向け注記

### 現状コードの確認（着手前に必ず実行すること）

```bash
grep -rn "export\|redact" src/cli/deliver.rs | head -n 10  # PBI 11 の着地点
grep -rn "dialog" gui/src-tauri/capabilities/default.json  # 現行権限の確認
grep -rn "save" gui/src-tauri/ --include="*.rs" | head     # save 未実装の確認
```

### 実装手順

1. IPC の RED→GREEN（出力一致 pin）
2. UI＋辞書（キャンセル不変を含む）
3. 権限追加時は deny を回す
4. CP932 下限更新＋smoke 拡張＋web 側削除
5. docs 同期＋全ゲート緑でコミット

### 落とし穴

- バンドル内容の差分は情報漏洩に直結する。一致テストは厳密比較にする
- `gen/schemas/` は手編集しない（ビルド再生成の想定。差分確認を残す）

## Definition of Done

- [ ] 全 BDD シナリオが自動テストまたは実行証拠として担保されている
- [ ] `cargo test --workspace` / `e2e-gui.sh` / `web-check` / `cargo deny check` が全て緑
- [ ] コードレビュー完了（SDD のタスクレビュー + ブランチ全体レビュー）
- [ ] グリーン後のリファクタリング完了
- [ ] README（両言語）と spec gui.md の同期済み
