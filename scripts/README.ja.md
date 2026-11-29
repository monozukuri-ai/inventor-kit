# 公開開発ツール

[English](README.md) | 日本語

Python 3.11 以降を使用します。通常の再現手順は [開発ガイド](../docs/development.ja.md)にあります。
詳細結果の既定保存先は `internal/reports/latest/` です。内部資料がない clone でも実行できます。

| ツール | 役割 |
| --- | --- |
| `fetch_public_samples.py`, `fetch_assembly_samples.py`, `fetch_drawing_samples.py` | 固定した出典から fixture を取得 |
| `check_corpus.py`, `corpus_manifest.py`, `run_tests.py` | hash と split の検査、skip を許さないテスト |
| `validate_public_samples.py` | コンテナ・共通モデル・形状・任意オラクルの段階別検証 |
| `validate_document_samples.py`, `validate_candidate_samples.py` | 属性・保存候補・出典の検証 |
| `validate_geometry.py`, `validate_components.py`, `validate_topology.py` | 固定形状量と曲線・曲面・トポロジの検証 |
| `validate_tolerant_trims.py` | [トレラント・有限 UV 対応](../docs/tolerant-trims.ja.md)と固定した元データの要素を照合 |
| `validate_analytic_closure.py` | [円筒継ぎ目・シェル閉鎖・STEP・メッシュ](../docs/validation.ja.md#再現と任意のオラクル)を検証し、開いた補助 body の失敗を保持 |
| `validate_revolution_trims.py` | FTC10/CTC02 の修正面・元の境界保持・STEP・メッシュを検証。公開 cq-acis 0.4.3 以降が必要 |
| `validate_assembly.py` | IAM 参照・配置・欠落・STEP の回帰と保留検証 |
| `benchmark_parser.py`, `seed_fuzz_corpus.py`, `run_fuzz.py` | 固定入力の計測と bounded ASan fuzz |
| `capture_vendor_oracle.py`, `capture_model_states.py` | 任意の Windows / Autodesk オラクル取得 |
| `drawing_corpus.py`, `capture_drawing_oracle.py`, `drawing_oracle_contract.py`, `validate_drawing_oracle.py` | IDWコーパスと[比較値スキーマ](../schemas/drawing-oracle-v1.schema.json)。オプションは各コマンドの`--help`を参照 |
| `validate_drawing_inventory.py` | 回帰用IDWの構造・暫定フィールド・元バイト範囲を検証。[図面表示](../docs/drawing.ja.md)の適格化ではない |
| `check_legacy_drawings.py` | 手元のディレクトリにある非公開のsegment major 11〜14のIDWを再確認(`--input`または`INVENTOR_KIT_LEGACY_DRAWINGS`)。構造の件数だけを出し、CIでは実行しない |
| `oracle_contract.py`, `compare_state_candidates.py`, `ezdxf_oracle.py` | オラクル契約と比較 |
| `bump_version.py`, `versioning.py` | Cargoの代表版数とlockを一括更新。`--check --tag vX.Y.Z`で読取り専用の整合性検査 |
| `bump_acis.py` | 共通の ACIS 依存（`acis-core`・`acis-py-bridge`・`cq-acis`）を公開済みの patch 版へ一括更新。pin・Python の下限・文書・lock・Rust の通知をまとめて書き換える |
| `check_assembly_writer.py` | 内部資料への依存がないtyped IAM初期値を検査 |
| `smoke_writer.py` | 合成部品・STEP・移動可能なIAM bundleを使うインストール済みAPI/CLI writerの検査 |
| `check_dependencies.py`, `check_distribution.py`, `smoke_distribution.py`, `check_release.py` | 依存・配布物・隔離インストール・公開ゲート |
| `check_public_tree.py`, `summarize_validation.py` | 公開リンクの検査、公開用集計の生成 |

一時的な依存 patch、初期のバイト列探索、作業経緯の調査コードは `internal/scripts/` に保存します。
公開 CI はそれらのコードを呼び出しません。
