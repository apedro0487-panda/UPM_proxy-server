export type ProxyProtocol = "socks" | "http";
export interface ProxyProfile {
  name: string;
  protocol: ProxyProtocol;
  server: string;
  port: number;
  username?: string;
  password?: string;
}
export interface EngineStatus {
  running: boolean;
  message: string;
}
