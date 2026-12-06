# GameEval Studio 后端 Rust 迁移说明（PORTING）

本文档记录将 `Tools/game-eval-studio/server/`（Node.js + Fastify + Better Auth + `pg`）完整替换为原生 Rust 后端（`backend/`：Tokio + Axum + SQLx + Argon2id/scrypt）的映射关系、刻意差异与验证结果。

## 1. 模块与 API 映射

| 原 TypeScript 模块 | Rust 对应模块 | 职责 |
| --- | --- | --- |
| `server/config.ts` | `backend/src/config.rs` | 环境变量校验（`DATABASE_URL`、`AUTH_SECRET`、`APP_URL`、`PORT`、`NODE_ENV`、`ACCESS_MODE`），新增 `HOST`、`STATIC_ROOT`、`DATABASE_MAX_CONNECTIONS` |
| `server/application/errors.ts` | `backend/src/error.rs` | `AppError` 枚举（`thiserror`），严格区分应用错误与 HTTP 状态码映射 |
| `server/application/ports.ts` | `backend/src/ports.rs` | `IdentityProvider`、`WorkspaceRepository`、`AccountRepository`、`InvitationRepository`、`InvitationTokens`、`Clock`、`HealthCheck` trait 边界 |
| `server/application/services.ts` | `backend/src/application.rs` | 权限检查、邀请一次性消费政策、工作区乐观锁 `revision` 校验与冻结快照不可变校验 |
| `shared/model.ts`、`shared/preferences.ts`、`shared/contracts.ts`、`shared/domain.ts` | `backend/src/domain.rs` | 严格强类型契约（`#[serde(deny_unknown_fields)]`）、`validate_task` 与 `parse_workspace_value` |
| `server/infrastructure/better-auth.ts`、`server/infrastructure/tokens.ts` | `backend/src/crypto.rs`、`backend/src/postgres.rs` | 原生会话认证、HMAC-SHA256 签名 Cookie、Argon2id 密码哈希（兼容旧 Better Auth `scrypt` 并在登录时透明升级）、SHA-256 邀请令牌与 PostgreSQL `rateLimit` 限流 |
| `server/infrastructure/postgres/{migrations,repositories,maintenance}.ts` | `backend/src/postgres.rs` | 复用 100% 兼容的 PostgreSQL 表结构、Advisory Lock 迁移/管理员初始化、`FOR UPDATE` 行锁事务 |
| `server/transport/fastify.ts` | `backend/src/http.rs`、`backend/src/rate_limit.rs` | Axum 路由、安全响应头、精确 `Origin` 校验、1-hop 代理真实 IP 提取、200/min 全局与 5/min 注册限流、10 MiB 请求体上限、静态资源 + SPA 回退 |
| `server/index.ts`、`server/manage.ts` | `backend/src/main.rs` | 单二进制多子命令：`serve`、`migrate`、`admin`、`reset-password`、`healthcheck`（容器健康检查无需 Node/curl） |

## 2. 测试映射

| 原 TypeScript 测试 | Rust / E2E 测试 |
| --- | --- |
| `tests/config.test.ts`（2 项） | `backend/tests/config_tests.rs`（2 项） |
| `tests/application.test.ts`（2 项） | `backend/tests/application_tests.rs`（4 项，补充密码哈希兼容/Cookie 签名/领域校验） |
| `tests/server.test.ts`（12 项 PostgreSQL 集成） | `backend/tests/postgres_integration_tests.rs`（全 12 项核心场景 + 旧 `scrypt` 哈希透明升级 + `/health` 探针，通过 `npm run test:server` 启动临时 PostgreSQL 16 实测） |
| `tests/accounts_e2e.py`（Chromium 浏览器 E2E） | 通过更新后的 `tests/browser-server.ts` 驱动真实 Rust 二进制与真实 PostgreSQL 16 运行全部浏览器流程 |

## 3. 刻意差异与安全增强

1. **新密码哈希升级为 Argon2id，同时向后兼容旧 Better Auth `scrypt`**：
   - 新注册与重置密码使用 OWASP 推荐的 Argon2id（在 `tokio::task::spawn_blocking` 中执行，不阻塞异步事件循环）。
   - 对已有 PostgreSQL 数据库中 Better Auth 生成的 `salt:key`（`scrypt(N=16384, r=16, p=1, dkLen=64)` + NFKC）提供完整校验，登录成功后自动透明升级为 Argon2id。
   - 不存在用户登录时执行预计算 dummy Argon2id 校验，降低计时侧信道枚举风险。
2. **会话 Token 数据库防泄漏**：
   - 浏览器 Cookie 名称为 `gameeval.session_token`（公网 HTTPS 生产模式为 `__Secure-gameeval.session_token`），值采用 `raw_token.hmac_sha256` 签名；数据库 `session.token` 仅存 `SHA-256(raw_token)` 摘要，即使发生只读库泄漏也无法直接劫持活跃会话。
   - 保留 `endswith('session_token')`、`HttpOnly`、`SameSite=Lax` 及公网生产 `Secure` 约束，完全兼容前端与 `deploy/verify.py`。
3. **生产容器去 Node.js 化**：
   - `Dockerfile` 生产运行镜像仅为 `debian:bookworm-slim` + `ca-certificates` + 单一静态链接依赖极少的 Rust 二进制及前端 `dist/`，不再包含 Node.js 运行时；容器 `HEALTHCHECK` 由 `/app/game-eval-studio-server healthcheck` 自检完成。
   - 运维命令在容器内直接执行 `docker compose run --rm -T app migrate` / `admin` / `reset-password`。
4. **Unicode 字符长度校验**：
   - 原 Zod `.min()`/`.max()` 按 JS UTF-16 码元计数；Rust 实现按 Unicode 标量值（`.chars().count()`）计数，对中文及 ASCII 输入一致，对 4 字节 emoji 更符合人类字符数语义。

## 4. 保留的既有行为与兼容边界

- PostgreSQL 表名与列名（`"user"`、`session`、`account`、`verification`、`"rateLimit"`、`app_workspace`、`app_preferences`、`app_invite`）保持原样，确保 `deploy/init-db.sh`、`deploy/verify-restore.py` 与既有 `pg_dump` 备份可直接复用。
- `/api/auth/change-password` 在当前密码错误时继续返回 `400` 且含 `"code": "INVALID_PASSWORD"`，与前端 `src/api.ts` 错误文案映射保持一致。
- 所有写操作错误文案、状态码（400/401/403/404/409/413/429/500）、`Cache-Control: no-store` 与安全响应头与原后端保持一致。
