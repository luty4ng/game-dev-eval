import { useEffect, useRef, useState } from 'react';
import {
  Activity,
  BarChart3,
  Bot,
  CheckCheck,
  ClipboardCheck,
  Copy,
  Download,
  GitCompareArrows,
  Image as ImageIcon,
  Plus,
  Sparkles,
  Tag,
  Trash2,
  Upload,
  X,
} from 'lucide-react';
import {
  FAILURE_MODES,
  emptyRun,
  uid,
  type EvalRun,
  type FailureModeId,
  type Project,
} from '../../shared/model';
import {
  agreementMetrics,
  compareRuns,
  comparisonMarkdown,
  failureBreakdown,
  parseEvalRunJson,
  reviewSummary,
  runSummary,
} from '../../shared/domain';
import { analyzeTrajectory } from '../../shared/trajectory';
import { download, safeName } from '../export';
import { TrajectoryInspector } from './TrajectoryInspector';

type SubView = 'compare' | 'grade' | 'trajectory' | 'legacy';

const shortDimLabel: Record<string, string> = {
  '可运行性': '可运行',
  '功能正确性': '功能',
  '视觉表现': '视觉',
  '交互体验': '交互',
  '稳定性': '稳定',
  '性能': '性能',
  '工程质量': '工程',
};

export function RunsCompareTab({
  project,
  readOnly = false,
  onChange,
  onNotice,
}: {
  project: Project;
  readOnly?: boolean;
  onChange: (next: Project) => void;
  onNotice: (msg: string) => void;
}) {
  const runs = project.runs ?? [];
  const [subView, setSubView] = useState<SubView>(() => (runs.length > 0 ? 'compare' : 'legacy'));
  const [activeRunId, setActiveRunId] = useState<string>(() => runs[0]?.id ?? '');
  const [baselineId, setBaselineId] = useState<string>('');
  const [highlightedStep, setHighlightedStep] = useState<number | null>(null);
  const [newTagMode, setNewTagMode] = useState<FailureModeId>(FAILURE_MODES[0].id);
  const [newTagRule, setNewTagRule] = useState<string>('');
  const [newTagNote, setNewTagNote] = useState<string>('');
  const [importError, setImportError] = useState('');
  const runImportRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (runs.length > 0 && !runs.some(r => r.id === activeRunId)) {
      setActiveRunId(runs[0].id);
    }
    if (runs.length > 0 && subView === 'legacy' && !project.review.reviewer && !project.review.submission) {
      setSubView('compare');
    }
    if (runs.length === 0 && subView !== 'legacy' && subView !== 'compare') {
      setSubView('legacy');
    }
  }, [project.id, runs.length]);

  const activeRun = runs.find(r => r.id === activeRunId) ?? runs[0];
  const comparison = compareRuns(project.task, runs, baselineId || undefined);
  const failures = failureBreakdown(runs);

  const updateRuns = (nextRuns: EvalRun[]) => {
    if (readOnly) return;
    onChange({ ...project, runs: nextRuns, updatedAt: new Date().toISOString() });
  };

  const updateSingleRun = (nextRun: EvalRun) => {
    updateRuns(runs.map(r => (r.id === nextRun.id ? nextRun : r)));
  };

  const createNewRun = () => {
    const idx = runs.length + 1;
    const created = emptyRun(`Run #${idx}`, `model-candidate-${idx}`);
    updateRuns([...runs, created]);
    setActiveRunId(created.id);
    setSubView('grade');
    onNotice(`已新建运行记录「${created.label}」。`);
  };

  const duplicateRun = (run: EvalRun) => {
    const copy: EvalRun = {
      ...structuredClone(run),
      id: uid(),
      label: `${run.label}（副本）`,
      evaluatedAt: new Date().toISOString(),
    };
    updateRuns([...runs, copy]);
    setActiveRunId(copy.id);
    onNotice(`已复制运行记录「${copy.label}」。`);
  };

  const deleteRun = (id: string) => {
    const remaining = runs.filter(r => r.id !== id);
    updateRuns(remaining);
    setActiveRunId(remaining[0]?.id ?? '');
    if (!remaining.length) setSubView('legacy');
    onNotice('已删除该运行记录。');
  };

  const importAutoRun = async (file?: File) => {
    if (!file) return;
    setImportError('');
    try {
      const imported = parseEvalRunJson(await file.text(), project.task);
      updateRuns([...runs, imported]);
      setActiveRunId(imported.id);
      setSubView('grade');
      onNotice(`已导入自动评测结果「${imported.label}」，请复核 AI 预评分并完成人机校准。`);
    } catch (err) {
      setImportError(err instanceof Error ? err.message : String(err));
    } finally {
      if (runImportRef.current) runImportRef.current.value = '';
    }
  };

  const adoptHighConfidence = (run: EvalRun, threshold = 0.8) => {
    const nextMarks = { ...run.marks };
    let adopted = 0;
    for (const [ruleId, auto] of Object.entries(run.autoMarks)) {
      if (auto.confidence >= threshold && nextMarks[ruleId]?.score == null) {
        nextMarks[ruleId] = {
          score: auto.score,
          evidence: `[AI ${auto.verifier} · ${(auto.confidence * 100).toFixed(0)}%] ${auto.evidence || auto.reasoning}`,
        };
        adopted += 1;
      }
    }
    updateSingleRun({
      ...run,
      source: Object.keys(run.autoMarks).length ? 'hybrid' : run.source,
      marks: nextMarks,
    });
    onNotice(adopted > 0 ? `已采纳 ${adopted} 项高置信度（≥80%）AI 预评分。` : '没有待采纳的高置信度未评项。');
  };

  const jumpToStep = (runId: string, stepIndex?: number) => {
    setActiveRunId(runId);
    setSubView('trajectory');
    setHighlightedStep(stepIndex ?? null);
  };

  return (
    <div className="runs-workspace">
      <div className="section-title">
        <div>
          <h2>评测运行、多模型对比与轨迹归因</h2>
          <p>对比多个模型/Checkpoint 的加权分与失败模式，导入自动评测结果做人机校准，并下钻到 Agent 轨迹排错。</p>
        </div>
        <div className="section-actions">
          {runs.length > 0 && (
            <button
              type="button"
              className="button secondary compact"
              onClick={() => {
                download(comparisonMarkdown(project.task, runs), `${safeName(project.task.title)}-comparison.md`, 'text/markdown');
                onNotice('已导出多模型对比分析 Markdown 报告。');
              }}
            >
              <Download size={15} />导出对比报告
            </button>
          )}
          {!readOnly && (
            <>
              <button type="button" className="button secondary compact" onClick={() => runImportRef.current?.click()}>
                <Upload size={15} />导入自动评测 JSON
              </button>
              <button type="button" className="button primary compact" onClick={createNewRun}>
                <Plus size={15} />新增运行 Run
              </button>
              <input
                ref={runImportRef}
                type="file"
                hidden
                accept="application/json,.json"
                aria-label="导入自动评测结果 JSON"
                onChange={e => void importAutoRun(e.target.files?.[0])}
              />
            </>
          )}
        </div>
      </div>

      {importError && <p className="error-text inline-alert" role="alert">{importError}</p>}

      <div className="subview-bar" role="tablist" aria-label="评审与对比视图">
        <button
          type="button"
          role="tab"
          aria-selected={subView === 'compare'}
          className={subView === 'compare' ? 'active' : ''}
          onClick={() => setSubView('compare')}
        >
          <GitCompareArrows size={15} />多模型对比 {runs.length > 0 && <span className="pill-num">{runs.length}</span>}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={subView === 'grade'}
          className={subView === 'grade' ? 'active' : ''}
          disabled={!activeRun}
          onClick={() => setSubView('grade')}
        >
          <Sparkles size={15} />单 Run 校准打分
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={subView === 'trajectory'}
          className={subView === 'trajectory' ? 'active' : ''}
          disabled={!activeRun}
          onClick={() => setSubView('trajectory')}
        >
          <Activity size={15} />轨迹回放 {activeRun && activeRun.trajectory.length > 0 && <span className="pill-num">{activeRun.trajectory.length}</span>}
        </button>
        {!readOnly && (
          <button
            type="button"
            role="tab"
            aria-selected={subView === 'legacy'}
            className={subView === 'legacy' ? 'active' : ''}
            onClick={() => setSubView('legacy')}
          >
            <ClipboardCheck size={15} />单次草稿试评
          </button>
        )}
      </div>

      {subView === 'compare' && (
        <div className="compare-section">
          {!runs.length ? (
            <div className="empty-panel">
              <BarChart3 size={28} />
              <p>当前任务还没有多模型评测运行（Runs）。</p>
              <small>点击右上角「新增运行 Run」手动录入，或导入由 Python <code>game-eval-runner</code> 生成的 <code>eval-run.json</code>。</small>
            </div>
          ) : (
            <>
              <section className="panel">
                <div className="panel-heading">
                  <h3><GitCompareArrows size={17} />模型 × 维度横向对比矩阵</h3>
                  <label className="inline-select">
                    <span>对比基线</span>
                    <select value={comparison.baselineRunId ?? ''} onChange={e => setBaselineId(e.target.value)}>
                      {runs.map(r => (
                        <option key={r.id} value={r.id}>{r.label}</option>
                      ))}
                    </select>
                  </label>
                </div>
                <div className="table-scroll">
                  <table className="data-table">
                    <thead>
                      <tr>
                        <th>#</th>
                        <th>模型 / 运行</th>
                        <th className="num">总分</th>
                        <th className="num">差值</th>
                        <th>结论</th>
                        {comparison.activeDimensions.map(dim => (
                          <th className="num" key={dim} title={dim}>{shortDimLabel[dim] ?? dim}</th>
                        ))}
                        <th className="num">轨迹</th>
                        <th className="num">人机一致</th>
                        <th>操作</th>
                      </tr>
                    </thead>
                    <tbody>
                      {comparison.rows.map(row => {
                        const traj = analyzeTrajectory(row.run.trajectory);
                        const isBest = comparison.bestScore === row.summary.score && comparison.rows.length > 1;
                        const isWorst = comparison.worstScore === row.summary.score && comparison.rows.length > 1 && !isBest;
                        return (
                          <tr key={row.run.id} className={row.run.id === activeRun?.id ? 'selected-row' : ''}>
                            <td className="num rank-cell">{row.rank}</td>
                            <td>
                              <button
                                type="button"
                                className="run-link"
                                onClick={() => { setActiveRunId(row.run.id); setSubView('grade'); }}
                              >
                                <strong>{row.run.label}</strong>
                                <small>{row.run.modelId}{row.run.checkpoint ? ` · ${row.run.checkpoint}` : ''}</small>
                              </button>
                            </td>
                            <td className={`num score-cell ${isBest ? 'best-val' : isWorst ? 'worst-val' : ''}`}>
                              {row.summary.score.toFixed(1)}
                            </td>
                            <td className={`num ${row.deltaFromBaseline > 0 ? 'good-text' : row.deltaFromBaseline < 0 ? 'error-text' : 'muted'}`}>
                              {row.deltaFromBaseline === 0 ? '基线' : `${row.deltaFromBaseline > 0 ? '+' : ''}${row.deltaFromBaseline.toFixed(1)}`}
                            </td>
                            <td>
                              <span className={`badge ${row.summary.verdict === '通过' ? 'ready' : row.summary.complete ? 'error' : 'draft'}`}>
                                {row.summary.verdict}
                              </span>
                            </td>
                            {comparison.activeDimensions.map(dim => {
                              const found = row.summary.dimensions.find(d => d.dimension === dim);
                              const val = found?.pct ?? null;
                              const bestDim = val != null && comparison.bestByDimension[dim] === val && comparison.rows.length > 1;
                              const worstDim = val != null && comparison.worstByDimension[dim] === val && comparison.rows.length > 1 && !bestDim;
                              return (
                                <td key={dim} className={`num ${bestDim ? 'best-val' : worstDim ? 'worst-val' : ''}`}>
                                  {val != null ? `${val.toFixed(0)}%` : '—'}
                                </td>
                              );
                            })}
                            <td className="num">
                              {traj.totalSteps > 0 ? (
                                <button type="button" className="text-button" onClick={() => jumpToStep(row.run.id)}>
                                  {traj.totalSteps} 步
                                </button>
                              ) : '—'}
                            </td>
                            <td className="num">
                              {row.agreement.overlapCount > 0 ? `${row.agreement.withinOnePct?.toFixed(0)}%` : '—'}
                            </td>
                            <td>
                              <div className="row-actions">
                                <button type="button" className="text-button" onClick={() => { setActiveRunId(row.run.id); setSubView('grade'); }}>
                                  详情
                                </button>
                                {!readOnly && (
                                  <>
                                    <button type="button" className="icon-button tiny" title="复制运行" aria-label={`复制 ${row.run.label}`} onClick={() => duplicateRun(row.run)}>
                                      <Copy size={14} />
                                    </button>
                                    <button type="button" className="icon-button tiny danger" title="删除运行" aria-label={`删除 ${row.run.label}`} onClick={() => deleteRun(row.run.id)}>
                                      <Trash2 size={14} />
                                    </button>
                                  </>
                                )}
                              </div>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              </section>

              <section className="panel">
                <h3><Tag size={17} />Failure Mode 失败模式归因分布（共 {failures.totalTags} 项）</h3>
                {!failures.items.length ? (
                  <p className="muted">尚无已标记的失败模式。进入单 Run 详情或轨迹回放可绑定失败标签到具体步骤。</p>
                ) : (
                  <div className="failure-bars">
                    {failures.items.map(item => (
                      <div className="failure-bar-row" key={item.modeId}>
                        <div className="failure-bar-meta">
                          <span className="failure-cat">{item.category}</span>
                          <strong>{item.label}</strong>
                          <span className="num muted">{item.count} 次 · {item.sharePct.toFixed(0)}%</span>
                        </div>
                        <div className="bar-track">
                          <span style={{ width: `${Math.max(item.sharePct, 4)}%` }} />
                        </div>
                        <div className="failure-jumps">
                          {runs
                            .flatMap(run => run.failureTags
                              .filter(t => t.modeId === item.modeId)
                              .map((t, i) => ({ run, tag: t, key: `${run.id}-${i}` })))
                            .map(({ run, tag, key }) => (
                              <button
                                key={key}
                                type="button"
                                className="jump-chip"
                                onClick={() => {
                                  if (tag.stepIndex != null && run.trajectory.length > 0) jumpToStep(run.id, tag.stepIndex);
                                  else { setActiveRunId(run.id); setSubView('grade'); }
                                }}
                              >
                                {run.modelId}{tag.stepIndex != null ? ` · Step #${tag.stepIndex}` : ''}
                                {tag.ruleId ? ` (${tag.ruleId})` : ''}
                              </button>
                            ))}
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </section>

              {runs.some(r => r.artifacts.length > 0) && (
                <section className="panel">
                  <h3><ImageIcon size={17} />多模型固定机位视觉证据对比</h3>
                  <div className="artifact-compare-grid">
                    {comparison.rows.filter(r => r.run.artifacts.length > 0).map(row => (
                      <div className="artifact-column" key={row.run.id}>
                        <div className="artifact-col-head">
                          <strong>{row.run.label}</strong>
                          <span className="num">{row.summary.score.toFixed(1)} 分</span>
                        </div>
                        <div className="artifact-thumbs">
                          {row.run.artifacts.filter(a => a.kind === 'screenshot').map(art => (
                            <figure key={art.id} className="artifact-figure">
                              <img src={art.url} alt={art.label} loading="lazy" />
                              <figcaption>{art.label}</figcaption>
                            </figure>
                          ))}
                        </div>
                      </div>
                    ))}
                  </div>
                </section>
              )}
            </>
          )}
        </div>
      )}

      {subView === 'grade' && activeRun && (
        <SingleRunGrading
          project={project}
          runs={runs}
          run={activeRun}
          readOnly={readOnly}
          newTagMode={newTagMode}
          newTagRule={newTagRule}
          newTagNote={newTagNote}
          onSelectRun={setActiveRunId}
          onChangeNewTagMode={setNewTagMode}
          onChangeNewTagRule={setNewTagRule}
          onChangeNewTagNote={setNewTagNote}
          onUpdateRun={updateSingleRun}
          onAdoptHighConfidence={() => adoptHighConfidence(activeRun)}
          onJumpToStep={step => jumpToStep(activeRun.id, step)}
        />
      )}

      {subView === 'trajectory' && activeRun && (
        <div className="trajectory-container">
          <div className="run-selector-bar">
            <label className="inline-select">
              <span>当前回放 Run</span>
              <select value={activeRun.id} onChange={e => { setActiveRunId(e.target.value); setHighlightedStep(null); }}>
                {runs.map(r => (
                  <option key={r.id} value={r.id}>{r.label} ({r.trajectory.length} 步)</option>
                ))}
              </select>
            </label>
          </div>
          <TrajectoryInspector
            run={activeRun}
            readOnly={readOnly}
            highlightedStep={highlightedStep}
            onClearHighlight={() => setHighlightedStep(null)}
            onUpdateRun={updateSingleRun}
            onNotice={onNotice}
          />
        </div>
      )}

      {subView === 'legacy' && !readOnly && (
        <LegacyDraftReview project={project} onChange={onChange} />
      )}
    </div>
  );
}

function SingleRunGrading({
  project,
  runs,
  run,
  readOnly,
  newTagMode,
  newTagRule,
  newTagNote,
  onSelectRun,
  onChangeNewTagMode,
  onChangeNewTagRule,
  onChangeNewTagNote,
  onUpdateRun,
  onAdoptHighConfidence,
  onJumpToStep,
}: {
  project: Project;
  runs: EvalRun[];
  run: EvalRun;
  readOnly: boolean;
  newTagMode: FailureModeId;
  newTagRule: string;
  newTagNote: string;
  onSelectRun: (id: string) => void;
  onChangeNewTagMode: (m: FailureModeId) => void;
  onChangeNewTagRule: (r: string) => void;
  onChangeNewTagNote: (n: string) => void;
  onUpdateRun: (next: EvalRun) => void;
  onAdoptHighConfidence: () => void;
  onJumpToStep: (step: number) => void;
}) {
  const summary = runSummary(project.task, run);
  const agree = agreementMetrics(project.task, run);
  const hasAuto = Object.keys(run.autoMarks).length > 0;

  const setMark = (ruleId: string, patch: Partial<{ score: number | null; evidence: string }>) => {
    if (readOnly) return;
    onUpdateRun({
      ...run,
      source: hasAuto ? 'hybrid' : run.source,
      marks: {
        ...run.marks,
        [ruleId]: { ...(run.marks[ruleId] ?? { score: null, evidence: '' }), ...patch },
      },
    });
  };

  return (
    <div className="single-run-view">
      <section className="panel">
        <div className="run-selector-bar">
          <label className="inline-select">
            <span>当前评测 Run</span>
            <select value={run.id} onChange={e => onSelectRun(e.target.value)}>
              {runs.map(r => (
                <option key={r.id} value={r.id}>{r.label} · {r.modelId}</option>
              ))}
            </select>
          </label>
          {hasAuto && !readOnly && (
            <button type="button" className="button secondary compact" onClick={onAdoptHighConfidence}>
              <CheckCheck size={15} />一键采纳高置信 AI 预评（≥80%）
            </button>
          )}
        </div>

        <div className="form-grid">
          <label className="field">
            <span className="field-label">运行名称</span>
            <input disabled={readOnly} value={run.label} onChange={e => onUpdateRun({ ...run, label: e.target.value })} />
          </label>
          <label className="field">
            <span className="field-label">模型 / Checkpoint</span>
            <input disabled={readOnly} value={run.modelId} onChange={e => onUpdateRun({ ...run, modelId: e.target.value })} />
          </label>
          <label className="field">
            <span className="field-label">校准专家</span>
            <input disabled={readOnly} value={run.reviewer} placeholder="专家姓名或编号" onChange={e => onUpdateRun({ ...run, reviewer: e.target.value })} />
          </label>
          <label className="field">
            <span className="field-label">来源与成本（USD）</span>
            <div className="split-inputs">
              <select disabled={readOnly} value={run.source} onChange={e => onUpdateRun({ ...run, source: e.target.value as EvalRun['source'] })}>
                <option value="human">人工评审</option>
                <option value="auto">自动评测</option>
                <option value="hybrid">人机校准</option>
              </select>
              <input disabled={readOnly} type="number" step="0.01" min={0} value={run.costUsd} onChange={e => onUpdateRun({ ...run, costUsd: Number(e.target.value) })} />
            </div>
          </label>
        </div>

        <div className={`review-summary ${summary.complete ? 'complete' : ''}`}>
          <div>
            <strong>{summary.score.toFixed(1)}<small>/ 100</small></strong>
            <span>{summary.complete ? '加权总分' : '已评分部分的临时分'}</span>
          </div>
          <div>
            <span className={`badge ${summary.verdict === '通过' ? 'ready' : summary.complete ? 'error' : 'draft'}`}>{summary.verdict}</span>
            <p>证据完整 {summary.evidenced} / {project.task.rules.length} · 通过阈值 {project.task.passThreshold}</p>
            {summary.failedGates.length > 0 && (
              <p className="error-text">硬门槛失败：{summary.failedGates.map(r => r.id).join('、')}</p>
            )}
          </div>
          {agree.overlapCount > 0 && (
            <div className="agreement-box">
              <span>人机校准一致率（{agree.overlapCount} 项）</span>
              <strong>Exact {agree.exactMatchPct?.toFixed(0)}% · ±1 {agree.withinOnePct?.toFixed(0)}%</strong>
              <small>平均绝对偏差 MAE {agree.mae?.toFixed(2)}</small>
            </div>
          )}
        </div>
      </section>

      <section className="panel">
        <h3><Tag size={16} />Failure Mode 失败模式标签</h3>
        {run.failureTags.length > 0 ? (
          <div className="tag-row">
            {run.failureTags.map((tag, idx) => {
              const mode = FAILURE_MODES.find(m => m.id === tag.modeId);
              return (
                <span className="failure-chip" key={`${tag.modeId}-${idx}`}>
                  <strong>{mode?.label ?? tag.modeId}</strong>
                  {tag.ruleId && <span>· {tag.ruleId}</span>}
                  {tag.stepIndex != null && (
                    <button type="button" className="chip-jump" onClick={() => onJumpToStep(tag.stepIndex!)}>
                      Step #{tag.stepIndex}
                    </button>
                  )}
                  {tag.note && <span>· {tag.note}</span>}
                  {!readOnly && (
                    <button
                      type="button"
                      aria-label="删除失败标签"
                      onClick={() => onUpdateRun({ ...run, failureTags: run.failureTags.filter((_, i) => i !== idx) })}
                    >
                      <X size={12} />
                    </button>
                  )}
                </span>
              );
            })}
          </div>
        ) : (
          <p className="muted">本 Run 尚未标记失败模式。</p>
        )}
        {!readOnly && (
          <div className="inline-tag-form">
            <select aria-label="新增失败模式" value={newTagMode} onChange={e => onChangeNewTagMode(e.target.value as FailureModeId)}>
              {FAILURE_MODES.map(m => (
                <option key={m.id} value={m.id}>{m.category} · {m.label}</option>
              ))}
            </select>
            <select aria-label="关联规则" value={newTagRule} onChange={e => onChangeNewTagRule(e.target.value)}>
              <option value="">关联规则（可选）</option>
              {project.task.rules.map(r => (
                <option key={r.id} value={r.id}>{r.id} · {r.title}</option>
              ))}
            </select>
            <input aria-label="失败说明" placeholder="简述具体缺陷与复现位置" value={newTagNote} onChange={e => onChangeNewTagNote(e.target.value)} />
            <button
              type="button"
              className="button secondary compact"
              onClick={() => {
                onUpdateRun({
                  ...run,
                  failureTags: [
                    ...run.failureTags,
                    { modeId: newTagMode, ruleId: newTagRule || undefined, note: newTagNote.trim() || undefined },
                  ],
                });
                onChangeNewTagNote('');
              }}
            >
              添加标签
            </button>
          </div>
        )}
      </section>

      <div className="item-list">
        {project.task.rules.map(rule => {
          const mark = run.marks[rule.id];
          const auto = run.autoMarks[rule.id];
          const diff = mark?.score != null && auto ? mark.score - auto.score : null;
          return (
            <section className="review-item" key={rule.id}>
              <div className="review-title">
                <span className="item-id">{rule.id}</span>
                <h3>{rule.title || '未命名规则'}</h3>
                {rule.gate && <span className="badge gate">硬门槛</span>}
                <span className="weight-label">{rule.weight}%</span>
              </div>
              <p className="muted">{rule.method} · {rule.dimension}</p>

              {auto && (
                <div className="auto-judge-box">
                  <div className="auto-judge-head">
                    <span><Bot size={14} />AI 预评 ({auto.verifier})：<strong>{auto.score} / 4</strong></span>
                    <span className="num muted">置信度 {(auto.confidence * 100).toFixed(0)}%</span>
                    {diff != null && diff !== 0 && (
                      <span className="badge draft">专家修正 {diff > 0 ? `+${diff}` : diff}</span>
                    )}
                    {!readOnly && (
                      <button
                        type="button"
                        className="text-button"
                        onClick={() => setMark(rule.id, { score: auto.score, evidence: `[AI ${auto.verifier}] ${auto.evidence || auto.reasoning}` })}
                      >
                        采纳此项
                      </button>
                    )}
                  </div>
                  <p>{auto.reasoning}</p>
                  {auto.defects.length > 0 && (
                    <small className="warning-text">检出缺陷：{auto.defects.join('；')}</small>
                  )}
                </div>
              )}

              <div className="score-buttons" role="group" aria-label={`${rule.id} 专家评分`}>
                <button
                  type="button"
                  disabled={readOnly}
                  aria-pressed={mark?.score == null}
                  className={mark?.score == null ? 'selected' : ''}
                  onClick={() => setMark(rule.id, { score: null })}
                >
                  未评
                </button>
                {[0, 1, 2, 3, 4].map(score => (
                  <button
                    key={score}
                    type="button"
                    disabled={readOnly}
                    title={rule.anchors[score]}
                    aria-pressed={mark?.score === score}
                    className={mark?.score === score ? 'selected' : ''}
                    onClick={() => setMark(rule.id, { score })}
                  >
                    {score}
                  </button>
                ))}
              </div>
              <div className="selected-anchor">
                {mark?.score != null ? rule.anchors[mark.score] : '选择分数后显示对应锚点。'}
              </div>
              <label className="field">
                <span className="field-label">{rule.id} 专家校准证据</span>
                <textarea
                  disabled={readOnly}
                  rows={2}
                  value={mark?.evidence ?? ''}
                  placeholder={`所需证据：${rule.evidence}`}
                  onChange={e => setMark(rule.id, { evidence: e.target.value })}
                />
              </label>
            </section>
          );
        })}
      </div>
    </div>
  );
}

function LegacyDraftReview({ project: p, onChange }: { project: Project; onChange: (p: Project) => void }) {
  const review = p.review;
  const summary = reviewSummary(p.task, review);
  const update = (next: Project['review']) => onChange({ ...p, review: next, updatedAt: new Date().toISOString() });
  const mark = (id: string, patch: Partial<Project['review']['marks'][string]>) =>
    update({ ...review, marks: { ...review.marks, [id]: { ...(review.marks[id] ?? { score: null, evidence: '' }), ...patch } } });

  return (
    <>
      <section className="panel">
        <div className="form-grid">
          <label className="field">
            <span className="field-label">评审专家</span>
            <input aria-label="评审专家" value={review.reviewer} onChange={e => update({ ...review, reviewer: e.target.value })} placeholder="填写专家姓名或内部编号" />
          </label>
          <label className="field">
            <span className="field-label">匿名提交标识</span>
            <input aria-label="匿名提交标识" value={review.submission} onChange={e => update({ ...review, submission: e.target.value })} placeholder="例如：submission-014" />
          </label>
        </div>
        <div className={`review-summary ${summary.complete ? 'complete' : ''}`}>
          <div>
            <strong>{summary.score.toFixed(1)}<small>/ 100</small></strong>
            <span>{summary.complete ? '加权总分' : '已评分部分的临时分'}</span>
          </div>
          <div>
            <span className={`badge ${summary.verdict === '通过' ? 'ready' : summary.complete ? 'error' : 'draft'}`}>{summary.verdict}</span>
            <p>证据完整 {summary.evidenced} / {p.task.rules.length} · 通过阈值 {p.task.passThreshold}</p>
            {summary.failedGates.length > 0 && <p className="error-text">硬门槛失败：{summary.failedGates.map(r => r.id).join('、')}</p>}
            {!summary.valid && <p className="warning-text">任务质量检查未通过，暂不能生成正式结论。</p>}
          </div>
        </div>
      </section>
      <div className="item-list">
        {p.task.rules.map(r => (
          <section className="review-item" key={r.id}>
            <div className="review-title">
              <span className="item-id">{r.id}</span>
              <h3>{r.title || '未命名规则'}</h3>
              {r.gate && <span className="badge gate">硬门槛</span>}
              <span className="weight-label">{r.weight}%</span>
            </div>
            <p className="muted">{r.method} · {r.dimension}</p>
            <div className="score-buttons" role="group" aria-label={`${r.id} 评分`}>
              <button aria-pressed={review.marks[r.id]?.score == null} className={review.marks[r.id]?.score == null ? 'selected' : ''} onClick={() => mark(r.id, { score: null })}>未评</button>
              {[0, 1, 2, 3, 4].map(score => (
                <button key={score} aria-label={`${r.id} 评分 ${score}`} title={r.anchors[score]} aria-pressed={review.marks[r.id]?.score === score} className={review.marks[r.id]?.score === score ? 'selected' : ''} onClick={() => mark(r.id, { score })}>
                  {score}
                </button>
              ))}
            </div>
            <div className="selected-anchor">{review.marks[r.id]?.score != null ? r.anchors[review.marks[r.id].score!] : '选择分数后显示对应锚点。'}</div>
            <label className="field">
              <span className="field-label">{r.id} 证据与评语</span>
              <textarea aria-label={`${r.id} 证据与评语`} rows={2} value={review.marks[r.id]?.evidence ?? ''} placeholder="例如：playthrough.mp4 00:12–00:38；日志路径；观察结果与扣分原因" onChange={e => mark(r.id, { evidence: e.target.value })} />
              <small>所需证据：{r.evidence}</small>
            </label>
          </section>
        ))}
      </div>
      <section className="panel">
        <label className="field">
          <span className="field-label">标准校准备注</span>
          <textarea rows={3} value={review.notes} onChange={e => update({ ...review, notes: e.target.value })} placeholder="记录锚点歧义、采样限制与后续调整建议" />
        </label>
        <p className="subtle-note">修改需求或规则后，当前试评会清空，需在新标准上重新评判。</p>
      </section>
    </>
  );
}
