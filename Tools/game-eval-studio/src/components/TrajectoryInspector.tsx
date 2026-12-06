import { useEffect, useRef, useState } from 'react';
import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Clock,
  Cpu,
  Image as ImageIcon,
  Layers,
  Tag,
  Terminal,
  Upload,
  Wrench,
  X,
} from 'lucide-react';
import { FAILURE_MODES, type EvalRun, type FailureModeId, type FailureTag } from '../../shared/model';
import { analyzeTrajectory, parseTrajectoryJsonl } from '../../shared/trajectory';

type FilterKind = 'all' | 'errors' | 'tools' | 'artifacts' | 'tagged';

const phaseLabels: Record<string, string> = {
  plan: '规划 Plan',
  tool: '工具 Tool',
  observe: '观察 Observe',
  verify: '验证 Verify',
  final: '总结 Final',
};

export function TrajectoryInspector({
  run,
  readOnly = false,
  highlightedStep,
  onClearHighlight,
  onUpdateRun,
  onNotice,
}: {
  run: EvalRun;
  readOnly?: boolean;
  highlightedStep?: number | null;
  onClearHighlight?: () => void;
  onUpdateRun: (next: EvalRun) => void;
  onNotice: (msg: string) => void;
}) {
  const [filter, setFilter] = useState<FilterKind>('all');
  const [expandedOutputs, setExpandedOutputs] = useState<Record<number, boolean>>({});
  const [taggingStep, setTaggingStep] = useState<number | null>(null);
  const [draftMode, setDraftMode] = useState<FailureModeId>(FAILURE_MODES[0].id);
  const [draftNote, setDraftNote] = useState('');
  const [importError, setImportError] = useState('');
  const fileRef = useRef<HTMLInputElement>(null);

  const metrics = analyzeTrajectory(run.trajectory);
  const ordered = [...run.trajectory].sort((a, b) => a.stepIndex - b.stepIndex);

  useEffect(() => {
    if (highlightedStep == null) return;
    setFilter('all');
    const timer = setTimeout(() => {
      document.getElementById(`traj-step-${highlightedStep}`)?.scrollIntoView({ behavior: 'smooth', block: 'center' });
    }, 60);
    return () => clearTimeout(timer);
  }, [highlightedStep]);

  const tagsForStep = (stepIndex: number) =>
    run.failureTags.filter(t => t.stepIndex === stepIndex);

  const filtered = ordered.filter(step => {
    if (filter === 'errors') return step.isError;
    if (filter === 'tools') return Boolean(step.toolName);
    if (filter === 'artifacts') return Boolean(step.artifactRef);
    if (filter === 'tagged') return tagsForStep(step.stepIndex).length > 0;
    return true;
  });

  const handleImport = async (file?: File) => {
    if (!file) return;
    setImportError('');
    try {
      const steps = parseTrajectoryJsonl(await file.text());
      onUpdateRun({ ...run, trajectory: steps });
      onNotice(`已导入 ${steps.length} 步 Agent 轨迹到「${run.label}」。`);
    } catch (err) {
      setImportError(err instanceof Error ? err.message : String(err));
    } finally {
      if (fileRef.current) fileRef.current.value = '';
    }
  };

  const addStepTag = (stepIndex: number) => {
    const nextTag: FailureTag = {
      modeId: draftMode,
      stepIndex,
      note: draftNote.trim() || undefined,
    };
    onUpdateRun({ ...run, failureTags: [...run.failureTags, nextTag] });
    setTaggingStep(null);
    setDraftNote('');
    onNotice(`已将失败模式锚定到 Step #${stepIndex}。`);
  };

  const removeTag = (target: FailureTag) => {
    const idx = run.failureTags.indexOf(target);
    if (idx < 0) return;
    onUpdateRun({ ...run, failureTags: run.failureTags.filter((_, i) => i !== idx) });
  };

  return (
    <div className="trajectory-view">
      <div className="metric-strip" aria-label="Agent 过程指标">
        <div className="metric-cell">
          <span>总步数</span>
          <strong>{metrics.totalSteps}</strong>
          <small>工具调用 {metrics.toolCallCount} 次</small>
        </div>
        <div className="metric-cell">
          <span>工具成功率</span>
          <strong className={metrics.toolSuccessRate < 70 ? 'warning-text' : ''}>{metrics.toolSuccessRate.toFixed(1)}%</strong>
          <small>报错步 {metrics.errorCount} 次</small>
        </div>
        <div className="metric-cell">
          <span>重复循环率</span>
          <strong className={metrics.loopRate > 15 ? 'error-text' : ''}>{metrics.loopRate.toFixed(1)}%</strong>
          <small>循环步 {metrics.loopSteps} 次</small>
        </div>
        <div className="metric-cell">
          <span>首错自修复率</span>
          <strong className={metrics.errorCount > 0 && metrics.selfCorrectionRate >= 80 ? 'good-text' : ''}>
            {metrics.errorCount > 0 ? `${metrics.selfCorrectionRate.toFixed(1)}%` : '无报错'}
          </strong>
          <small>{metrics.errorCount > 0 ? `自修复 ${metrics.selfCorrections}/${metrics.errorCount}` : '一次收敛'}</small>
        </div>
        <div className="metric-cell">
          <span>Token / 耗时</span>
          <strong>{metrics.totalTokens ? `${(metrics.totalTokens / 1000).toFixed(1)}k` : '—'}</strong>
          <small>{metrics.totalDurationMs ? `${(metrics.totalDurationMs / 1000).toFixed(1)}s` : '未记录'}</small>
        </div>
      </div>

      <div className="toolbar-row">
        <div className="filter-pills" role="group" aria-label="轨迹步骤筛选">
          {(
            [
              ['all', `全部 (${ordered.length})`],
              ['errors', `仅报错 (${metrics.errorCount})`],
              ['tools', `工具调用 (${metrics.toolCallCount})`],
              ['artifacts', `带截图 (${ordered.filter(s => s.artifactRef).length})`],
              ['tagged', `已标归因 (${ordered.filter(s => tagsForStep(s.stepIndex).length > 0).length})`],
            ] as const
          ).map(([key, label]) => (
            <button
              key={key}
              type="button"
              className={`filter-pill ${filter === key ? 'active' : ''}`}
              aria-pressed={filter === key}
              onClick={() => { setFilter(key); onClearHighlight?.(); }}
            >
              {label}
            </button>
          ))}
        </div>
        {!readOnly && (
          <div className="toolbar-actions">
            <button type="button" className="button secondary compact" onClick={() => fileRef.current?.click()}>
              <Upload size={15} />导入 trajectory.jsonl
            </button>
            <input
              ref={fileRef}
              type="file"
              hidden
              accept=".jsonl,.json,.txt"
              aria-label="导入 Agent 轨迹文件"
              onChange={e => void handleImport(e.target.files?.[0])}
            />
          </div>
        )}
      </div>

      {importError && <p className="error-text inline-alert" role="alert">{importError}</p>}

      {!ordered.length ? (
        <div className="empty-panel">
          <Layers size={28} />
          <p>当前 Run 尚未附加 Agent 轨迹。</p>
          <small>可通过 <code>game-eval-runner</code> 适配器将 OpenAI / Claude Code / Codex 日志转为 <code>trajectory.jsonl</code> 后导入回放。</small>
        </div>
      ) : !filtered.length ? (
        <div className="empty-panel">当前筛选条件下没有匹配的步骤。</div>
      ) : (
        <ol className="traj-timeline">
          {filtered.map(step => {
            const stepTags = tagsForStep(step.stepIndex);
            const isHighlighted = highlightedStep === step.stepIndex;
            const longOutput = (step.toolOutput?.length ?? 0) > 220;
            const expanded = Boolean(expandedOutputs[step.stepIndex]);
            return (
              <li
                key={step.stepIndex}
                id={`traj-step-${step.stepIndex}`}
                className={`traj-step ${step.isError ? 'is-error' : ''} ${isHighlighted ? 'is-highlighted' : ''}`}
              >
                <div className="traj-step-head">
                  <span className="step-num">Step #{step.stepIndex}</span>
                  <span className={`phase-badge phase-${step.phase}`}>{phaseLabels[step.phase] ?? step.phase}</span>
                  {step.isError ? (
                    <span className="badge error"><AlertTriangle size={12} />报错{step.errorSignature ? ` · ${step.errorSignature}` : ''}</span>
                  ) : step.phase === 'verify' ? (
                    <span className="badge ready"><CheckCircle2 size={12} />验证通过</span>
                  ) : null}
                  <span className="step-meta">
                    {step.tokens != null && <span><Cpu size={12} />{step.tokens} tok</span>}
                    {step.durationMs != null && <span><Clock size={12} />{(step.durationMs / 1000).toFixed(2)}s</span>}
                  </span>
                  {!readOnly && (
                    <button
                      type="button"
                      className="text-button compact-link"
                      onClick={() => setTaggingStep(taggingStep === step.stepIndex ? null : step.stepIndex)}
                    >
                      <Tag size={13} />标记归因
                    </button>
                  )}
                </div>

                <p className="traj-thought">{step.thought}</p>

                {step.toolName && (
                  <div className="traj-tool-box">
                    <div className="traj-tool-line">
                      <Wrench size={13} />
                      <code>{step.toolName}</code>
                      {step.toolArgs && <code className="tool-args">{step.toolArgs}</code>}
                    </div>
                    {step.toolOutput && (
                      <div className={`traj-output ${step.isError ? 'error-output' : ''}`}>
                        <div className="traj-output-head">
                          <span><Terminal size={12} />输出</span>
                          {longOutput && (
                            <button
                              type="button"
                              className="text-button"
                              onClick={() => setExpandedOutputs(prev => ({ ...prev, [step.stepIndex]: !expanded }))}
                            >
                              {expanded ? <><ChevronDown size={13} />收起</> : <><ChevronRight size={13} />展开全部 ({step.toolOutput.length} 字)</>}
                            </button>
                          )}
                        </div>
                        <pre>{longOutput && !expanded ? `${step.toolOutput.slice(0, 220)}…` : step.toolOutput}</pre>
                      </div>
                    )}
                  </div>
                )}

                {step.artifactRef && (
                  <div className="traj-artifact">
                    <span><ImageIcon size={13} />关联证据画面</span>
                    <img src={step.artifactRef} alt={`Step ${step.stepIndex} 证据截图`} loading="lazy" />
                  </div>
                )}

                {stepTags.length > 0 && (
                  <div className="tag-row">
                    {stepTags.map((tag, idx) => {
                      const mode = FAILURE_MODES.find(m => m.id === tag.modeId);
                      return (
                        <span className="failure-chip" key={`${tag.modeId}-${idx}`}>
                          <Tag size={12} />
                          <strong>{mode?.label ?? tag.modeId}</strong>
                          {tag.note && <span>· {tag.note}</span>}
                          {!readOnly && (
                            <button type="button" aria-label="移除该失败标签" onClick={() => removeTag(tag)}>
                              <X size={12} />
                            </button>
                          )}
                        </span>
                      );
                    })}
                  </div>
                )}

                {!readOnly && taggingStep === step.stepIndex && (
                  <div className="inline-tag-form">
                    <select
                      aria-label="选择失败模式"
                      value={draftMode}
                      onChange={e => setDraftMode(e.target.value as FailureModeId)}
                    >
                      {FAILURE_MODES.map(m => (
                        <option key={m.id} value={m.id}>{m.category} · {m.label}</option>
                      ))}
                    </select>
                    <input
                      aria-label="归因备注"
                      placeholder="补充该步失败原因（可选）"
                      value={draftNote}
                      onChange={e => setDraftNote(e.target.value)}
                    />
                    <button type="button" className="button primary compact" onClick={() => addStepTag(step.stepIndex)}>
                      绑定到 Step #{step.stepIndex}
                    </button>
                  </div>
                )}
              </li>
            );
          })}
        </ol>
      )}
    </div>
  );
}
