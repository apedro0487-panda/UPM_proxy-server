import { invoke } from "@tauri-apps/api/core";
import type { ProxyProfile, EngineStatus } from "../types";

const isTauri = () => "__TAURI_INTERNALS__" in window;

export async function connectProxy(profile: ProxyProfile): Promise<string> {
  if (!isTauri()) throw new Error("데스크톱 앱에서 실행해야 프록시 엔진을 제어할 수 있습니다.");
  return invoke<string>("connect_proxy", { profile });
}
export async function disconnectProxy(): Promise<string> {
  if (!isTauri()) throw new Error("데스크톱 앱에서 실행해야 합니다.");
  return invoke<string>("disconnect_proxy");
}
export async function getEngineStatus(): Promise<EngineStatus> {
  if (!isTauri()) return { running: false, message: "브라우저 미리보기 모드" };
  return invoke<EngineStatus>("engine_status");
}
export async function testEngine(): Promise<string> {
  if (!isTauri()) throw new Error("데스크톱 앱에서 실행해야 합니다.");
  return invoke<string>("test_engine");
}
export async function validateProxyConfig(
  profile: ProxyProfile
): Promise<string> {
  if (!isTauri()) throw new Error("데스크톱 앱에서 실행해야 합니다.");
  return invoke<string>("validate_proxy_config", { profile });
}
export async function recoverOrphanedEngine(): Promise<string> {
  if (!isTauri()) throw new Error("데스크톱 앱에서 실행해야 합니다.");
  return invoke<string>("recover_orphaned_engine");
}
