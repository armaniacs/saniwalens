# PBI: mixed-harness analyze fixture + attribution test

## ユーザーストーリー
将来の view 開発者として、claude と opencode（将来の harness も）のセッションが混ざった
fixture と、それを検証するテストがほしい。なぜなら単一 harness の fixture では
harness 横断の集計・表示の回帰を検出できず、ablation（2026-12-07）の held-out probe が
まさにその欠陥で multi-store 完全性を測れなかったから。

## ビジネス価値
- 将来の view PBI がそのまま再利用できる混合 fixture（`tests/common` 入り）。
- harness 横断回帰を CI で検出できるようになり、目視レビューへの依存を減らす。
- 測定方法：新テストが green で、意図的に片 harness を欠落させた fixture では red になること。

## BDD受け入れシナリオ

```gherkin
Scenario: 混合ストアの両harnessが正しく帰属する
  Given claude の JSONL セッションと opencode の session DB を含む scratch ルート
  When 両方を analyze して store に取り込む
  Then sessions/events の問い合わせ結果に両 harness の行が含まれ、
    各行の harness 帰属が正しい

Scenario: 片harness欠落は検出される
  Given 片方の harness 入力だけを持つ scratch ルート
  When 取り込んで帰属を数える
  Then 存在しない harness の行数は 0 で、テストはその差分を表明できる
    （fixture ミスを green にしない）
```

## 受け入れ基準
- [ ] `tests/` 配下に混合 fixture ビルダー（synthetic のみ。実 transcript 禁止。
      `session-data-privacy.md` 遵守）が存在する
- [ ] 上記2シナリオを自動テストとして実装し、CI でパスする
- [ ] 既存の単一 harness goldens（`e2e_golden_harness` 等）に影響しない
- [ ] `cargo test` 全体が green、`cargo fmt`・`clippy` が clean

## テスト戦略（t_wadaスタイル）

### E2Eテスト
- 混合 fixture → analyze → store の問い合わせで両 harness の行と帰属を表明（本 PBI の主成果物）

### 統合テスト
- 中程度：なし（既存の per-harness goldens がカバー。追加は実装者の判断）

### 単体テスト
- 多数：不要。本 PBI は fixture＋E2E の垂直スライスに限定する

## 実装アプローチ
- **Outside-In**: E2Eテスト（red）→ fixture ビルダー → green → refactor
- **Red-Green-Refactor**: 既存パターン（`analyze_template_parity.rs` の claude fixture、
  `e2e_golden_harness.rs` の opencode DB fixture）を合成する
- 1ストアに両 harness が共存できない設計なら、その制約をテスト名とコメントに明記し、
  代わりに「2ストア横断の読み取り」で表明する（実装者調整可）

## 見積もり
3 ストーリーポイント（fixture 合成＋E2E 1件。要チームでの見積もり）

## 技術的考慮事項
- 依存関係: なし（既存 adapter・store API のみ）
- テスタビリティ: `ScratchDir` ガードを使用し、repo ツリーに生成物を残さない
- 非機能要件: なし

## 実装者向け注記

### 現状コードの確認
着手前に必ず実行すること（PBI 作成時に実施済み。2026-12-07）：
```bash
grep -rln "opencode" tests/*.rs          # per-harness goldens はある
grep -rn "mixed\|multi-harness\|cross-harness" tests/*.rs src/**/*.rs
# → 混合 fixture・混合テストは存在しないことを確認済み（"mixed" ヒットは
#    EOL/ANSI 等の無関係箇所のみ）。未実装。
```
- `--by-harness` フラグ自体は repo に存在しない（ablation 用の仮想要件）。
  本 PBI はフラグ実装ではなく、混合 fixture＋帰属テストの追加である。

### 実装手順
1. E2E テストを先に書く（red 確認。fixture ビルダーは空の scratch から始める）
2. `tests/common`（または既存配置に倣う）に混合 fixture ビルダーを追加
3. green → refactor（命名・重複排除）→ `cargo test` 全体 green を確認

### 落とし穴
- 実 transcript・実 config の混入は厳禁（`.gitignore`＋`no_harvested_data` tripwire が検出する）
- 既存 golden の bless し直しが必要になったら、差分をレビューしてから `UPDATE_GOLDEN=1`
- 並列実行時の共有 `CARGO_TARGET_DIR` による binary 競合に注意（各 run 固有の target dir 推奨。
  ablation 時の flakes 事例あり）

## Definition of Done
- [ ] 全BDDシナリオが自動テストとして実装されパスする
- [ ] `cargo test`・`cargo fmt --check`・`clippy` がすべて green/clean
- [ ] コードレビュー完了
- [ ] リファクタリング完了（グリーン後）
- [ ] ドキュメント更新済み（spec 変更を伴う場合のみ。`spec-sync.md` に従う）
