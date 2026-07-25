import { invoke } from "@tauri-apps/api/core";

export interface EmailHeader {
  id: string;
  thread_id: string;
  subject: string;
  from_address: string;
  to_address: string;
  date: number;
  snippet: string;
  is_read: boolean;
  labels: string[];
}

export interface AttachmentMeta {
  id: string;
  filename: string;
  mime_type: string;
  size: number;
}

export interface EmailDetail extends EmailHeader {
  body_html: string | null;
  body_text: string | null;
  attachments: AttachmentMeta[];
}

export interface MailLabel {
  id: string;
  name: string;
  label_type: string;
  unread_messages: number;
  total_messages: number;
}

export const api = {
  authenticate: (): Promise<string> => invoke("authenticate"),

  logout: (): Promise<void> => invoke("logout"),

  getAuthState: (): Promise<string | null> => invoke("get_auth_state"),

  syncEmails: (): Promise<void> => invoke("sync_emails"),

  getEmails: (label?: string, limit = 50, offset = 0): Promise<EmailHeader[]> =>
    invoke("get_emails", { label: label ?? null, limit, offset }),

  getEmailDetail: (id: string): Promise<EmailDetail | null> =>
    invoke("get_email_detail", { id }),

  searchEmails: (query: string): Promise<EmailHeader[]> =>
    invoke("search_emails", { query }),

  getLabels: (): Promise<MailLabel[]> => invoke("get_labels"),

  sendEmail: (to: string, subject: string, body: string): Promise<void> =>
    invoke("send_email", { to, subject, body }),

  executeRawSql: (sql: string): Promise<any> =>
    invoke("execute_raw_sql", { sql }),

  getMcpStatus: (): Promise<boolean> =>
    invoke("get_mcp_status"),

  setMcpStatus: (enabled: boolean): Promise<void> =>
    invoke("set_mcp_status", { enabled }),

  getMcpLogs: (): Promise<any[]> =>
    invoke("get_mcp_logs"),

  clearMcpLogs: (): Promise<void> =>
    invoke("clear_mcp_logs"),
};
