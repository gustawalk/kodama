export type Entry = {
  id: string;
  key: string;
  value: string;
  enabled: boolean;
  filePath?: string;
};
export type Variable = {
  id: string;
  name: string;
  value: string;
  secret: boolean;
};
export type Auth = {
  kind: string;
  username: string;
  password: string;
  token: string;
};
export type Body = { kind: string; text: string; fields: Entry[]; filePath?: string };
export type SocketMessageExample = {
  id: string;
  name: string;
  event: string;
  payload: string;
  format: "text" | "json";
};
export type SocketSettings = {
  path: string;
  namespace: string;
  auth: string;
  event: string;
  payload: string;
  format: "text" | "json";
  examples?: SocketMessageExample[];
  autoSenders?: SocketAutoSender[];
};
export type SocketAutoSender = SocketMessageExample & {
  enabled: boolean;
  intervalSeconds: number;
};
export type ApiRequest = {
  id: string;
  name: string;
  method: string;
  kind?: "http" | "websocket" | "socketio";
  socket?: SocketSettings;
  url: string;
  folderId: string | null;
  query: Entry[];
  pathParams: Entry[];
  headers: Entry[];
  auth: Auth;
  body: Body;
  preScript: string;
  postScript: string;
  trusted: boolean;
  timeoutMs: number | null;
  sourceKey?: string;
};
export type Folder = { id: string; name: string; parentId: string | null };
export type CollectionSource = {
  path: string;
  stamp: string;
  dependencies?: { path: string; stamp: string }[];
  lastSyncedAt: string;
  placeholders: string[];
  baseline: Record<string, ApiRequest>;
};
export type Collection = {
  id: string;
  name: string;
  variables: Variable[];
  folders: Folder[];
  requests: ApiRequest[];
  source?: CollectionSource;
};
export type Environment = { id: string; name: string; variables: Variable[] };
export type Store = {
  version: number;
  defaults: Variable[];
  collections: Collection[];
  environments: Environment[];
  activeEnvironmentId: string | null;
};
export type Workspace = { id: string; name: string; store: Store };
export type WorkspaceData = { version: number; activeWorkspaceId: string; workspaces: Workspace[] };
export const emptyStore = (): Store => ({
  version: 1,
  defaults: [],
  collections: [],
  environments: [],
  activeEnvironmentId: null,
});
export const freshWorkspaceData = (): WorkspaceData => {
  const id = uid();
  return {
    version: 1,
    activeWorkspaceId: id,
    workspaces: [{ id, name: "My workspace", store: emptyStore() }],
  };
};
export type RunResult = {
  url: string;
  status: number;
  statusText: string;
  headers: [string, string][];
  body: string;
  binary: boolean;
  size: number;
  elapsedMs: number;
  runtimeVariables: Record<string, string>;
};

export const uid = () => crypto.randomUUID();
export const entry = (): Entry => ({
  id: uid(),
  key: "",
  value: "",
  enabled: true,
});
export const variable = (): Variable => ({
  id: uid(),
  name: "",
  value: "",
  secret: false,
});
export const newRequest = (name = "New request", folderId: string | null = null): ApiRequest => ({
  id: uid(),
  name,
  method: "GET",
  kind: "http",
  url: "",
  folderId,
  query: [],
  pathParams: [],
  headers: [],
  auth: { kind: "none", username: "", password: "", token: "" },
  body: { kind: "json", text: "", fields: [] },
  preScript: "",
  postScript: "",
  trusted: true,
  timeoutMs: null,
});
export const newSocketRequest = (
  kind: "websocket" | "socketio",
  folderId: string | null = null,
): ApiRequest => ({
  ...newRequest(kind === "websocket" ? "New WebSocket" : "New Socket.IO", folderId),
  kind,
  socket: {
    path: "/socket.io/",
    namespace: "/",
    auth: "",
    event: "message",
    payload: "",
    format: "json",
  },
});
export const newCollection = (name = "New collection"): Collection => ({
  id: uid(),
  name,
  variables: [],
  folders: [],
  requests: [],
});
