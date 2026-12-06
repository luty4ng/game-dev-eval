import { useState } from 'react';
import { Database, Download, FileCode2, Filter } from 'lucide-react';
import type { Project } from '../../shared/model';
import {
  defaultDatasetFilter,
  exportPostTrainingDataset,
  type DatasetFilterOptions,
  type DatasetFormat,
} from '../../shared/datasetExport';
import { download } from '../export';

const formatMeta: Record<DatasetFormat, { title: string; subtitle: string; filename: string }> = {
  dpo: {
    title: 'DPO / Preference 偏好对',
    subtitle: '同任务多 Run 自动两两配对 {prompt, chosen, rejected, meta}，兼容 TRL / LLaMA-Factory。',
    filename: 'dpo.jsonl',
  },
  sft: {
    title: 'SFT 多轮轨迹数据',
    subtitle: '筛选高分轨迹并清洗死循环报错步，输出标准 OpenAI messages 格式。',
    filename: 'sft_trajectory.jsonl',
  },
  rlvr: {
    title: 'GRPO / RLVR 可验证奖励任务',
    subtitle: '输出 {task_id, prompt, env_spec, binary_gate_verifiers, shaped_reward_rubric}，兼容 verl。',
    filename: 'rlvr_tasks.jsonl',
  },
};

export function DatasetExportPanel({
  projects,
  currentProject,
  onNotice,
}: {
  projects: Project[];
  currentProject: Project;
  onNotice: (msg: string) => void;
}) {
  const [format, setFormat] = useState<DatasetFormat>('dpo');
  const [scope, setScope] = useState<'all' | 'current'>('all');
  const [options, setOptions] = useState<DatasetFilterOptions>(defaultDatasetFilter);

  const targetProjects = scope === 'all' ? projects : [currentProject];
  const result = exportPostTrainingDataset(targetProjects, format, options);
  const { funnel } = result;
  const previewRecords = result.records.slice(0, 3);

  const maxFunnel = Math.max(funnel.totalCandidates, 1);

  return (
    <section className="panel dataset-panel">
      <div className="panel-heading">
        <div>
          <h3><Database size={18} />评测驱动后训练数据导出（SFT / DPO / GRPO-RLVR）</h3>
          <p className="muted">{formatMeta[format].subtitle}</p>
        </div>
        <label className="inline-select">
          <span>导出范围</span>
          <select value={scope} onChange={e => setScope(e.target.value as 'all' | 'current')}>
            <option value="all">整个工作区（{projects.length} 题）</option>
            <option value="current">仅当前任务</option>
          </select>
        </label>
      </div>

      <div className="format-selector" role="group" aria-label="后训练数据格式">
        {(['dpo', 'sft', 'rlvr'] as const).map(key => (
          <button
            key={key}
            type="button"
            aria-pressed={format === key}
            className={`format-option ${format === key ? 'selected' : ''}`}
            onClick={() => setFormat(key)}
          >
            <strong>{formatMeta[key].title}</strong>
            <code>{formatMeta[key].filename}</code>
          </button>
        ))}
      </div>

      <div className="filter-grid">
        <label className="field">
          <span className="field-label">最低高分阈值（Chosen / SFT）</span>
          <input
            type="number"
            min={0}
            max={100}
            value={options.minChosenScore}
            onChange={e => setOptions(o => ({ ...o, minChosenScore: Number(e.target.value) }))}
          />
        </label>
        {format === 'dpo' && (
          <label className="field">
            <span className="field-label">DPO 最小分差 Δ</span>
            <input
              type="number"
              min={0}
              max={100}
              step="1"
              value={options.minScoreGap}
              onChange={e => setOptions(o => ({ ...o, minScoreGap: Number(e.target.value) }))}
            />
          </label>
        )}
        <div className="filter-checks">
          <label className="check-inline">
            <input
              type="checkbox"
              checked={options.requireChosenGate}
              onChange={e => setOptions(o => ({ ...o, requireChosenGate: e.target.checked }))}
            />
            <span>要求通过硬门槛 Gate</span>
          </label>
          {format !== 'rlvr' && (
            <>
              <label className="check-inline">
                <input
                  type="checkbox"
                  checked={options.calibratedOnly}
                  onChange={e => setOptions(o => ({ ...o, calibratedOnly: e.target.checked }))}
                />
                <span>仅限专家已校准样本</span>
              </label>
              <label className="check-inline">
                <input
                  type="checkbox"
                  checked={options.dropErrorLoops}
                  onChange={e => setOptions(o => ({ ...o, dropErrorLoops: e.target.checked }))}
                />
                <span>自动剔除死循环报错步</span>
              </label>
            </>
          )}
        </div>
      </div>

      <div className="funnel-box" aria-label="数据清洗漏斗统计">
        <div className="funnel-title">
          <Filter size={14} />
          <strong>清洗过滤漏斗</strong>
          <span className="muted">
            {funnel.droppedLoops > 0 || funnel.truncatedOutputs > 0
              ? `已剔除死循环 ${funnel.droppedLoops} 步 · 截断超长输出 ${funnel.truncatedOutputs} 处`
              : '实时按当前规则过滤与内容哈希去重'}
          </span>
        </div>
        <div className="funnel-bars">
          {(
            [
              ['初始候选', funnel.totalCandidates],
              ['硬门槛通过', funnel.afterGate],
              ['质量/分差达标', funnel.afterQuality],
              ['去重最终样本', funnel.afterDedup],
            ] as const
          ).map(([label, count]) => (
            <div className="funnel-step" key={label}>
              <span>{label}</span>
              <div className="bar-track">
                <span style={{ width: `${Math.round((count / maxFunnel) * 100)}%` }} />
              </div>
              <strong className="num">{count}</strong>
            </div>
          ))}
        </div>
      </div>

      <div className="dataset-actions">
        <button
          type="button"
          className="button primary"
          disabled={!result.records.length}
          onClick={() => {
            download(result.jsonl, formatMeta[format].filename, 'application/x-ndjson');
            onNotice(`已导出 ${result.records.length} 条 ${formatMeta[format].filename} 训练样本。`);
          }}
        >
          <Download size={16} />导出 {formatMeta[format].filename}（{result.records.length} 条）
        </button>
        <button
          type="button"
          className="button secondary"
          onClick={() => {
            download(result.dataCard, `data_card_${format}.md`, 'text/markdown');
            onNotice('已下载配套数据卡 data_card.md。');
          }}
        >
          <FileCode2 size={16} />下载 data_card.md
        </button>
      </div>

      <details className="preview-details" open={previewRecords.length > 0}>
        <summary>
          <FileCode2 size={15} />预览前 {previewRecords.length} 条 JSONL 样本（共 {result.records.length} 条）
        </summary>
        {previewRecords.length > 0 ? (
          <pre>{previewRecords.map(r => JSON.stringify(r, null, 2)).join('\n\n---\n\n')}</pre>
        ) : (
          <p className="muted" style={{ marginTop: 10 }}>当前过滤条件下无有效样本，请放宽最低分阈值或先添加/导入 Run 数据。</p>
        )}
      </details>
    </section>
  );
}
