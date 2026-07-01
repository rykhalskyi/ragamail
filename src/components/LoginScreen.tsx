import { Button } from "@/components/ui/button";
import { Mail, Lock, Globe } from "lucide-react";
import { useState } from "react";
import { api } from "@/lib/tauri";

interface LoginScreenProps {
  onSuccess: (email: string) => void;
}

export function LoginScreen({ onSuccess }: LoginScreenProps) {
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleLogin = async () => {
    setLoading(true);
    setError(null);
    try {
      const email = await api.authenticate();
      onSuccess(email);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="flex h-screen w-screen bg-background items-center justify-center">
      {/* Background gradient */}
      <div className="absolute inset-0 overflow-hidden pointer-events-none">
        <div className="absolute -top-40 -left-40 w-96 h-96 bg-blue-500/10 rounded-full blur-3xl" />
        <div className="absolute -bottom-40 -right-40 w-96 h-96 bg-violet-500/10 rounded-full blur-3xl" />
      </div>

      <div className="relative w-full max-w-sm px-6">
        {/* Logo */}
        <div className="flex flex-col items-center mb-10">
          <div className="w-16 h-16 rounded-2xl bg-gradient-to-br from-blue-500 to-violet-600 flex items-center justify-center shadow-xl shadow-blue-500/30 mb-4">
            <Mail className="w-8 h-8 text-white" />
          </div>
          <h1 className="text-2xl font-bold text-foreground">Ragamail</h1>
          <p className="text-sm text-muted-foreground mt-1">Fast, private desktop email</p>
        </div>

        {/* Card */}
        <div className="rounded-2xl border border-border bg-card/80 backdrop-blur-sm p-8 shadow-xl">
          <h2 className="text-lg font-semibold text-foreground mb-1">Sign in with Google</h2>
          <p className="text-sm text-muted-foreground mb-6">
            Your emails stay local. OAuth tokens are stored securely in your system keychain.
          </p>

          <Button
            onClick={handleLogin}
            disabled={loading}
            className="w-full gap-3 h-11 bg-gradient-to-r from-blue-500 to-violet-600 hover:from-blue-600 hover:to-violet-700 text-white font-medium shadow-lg shadow-blue-500/25 transition-all"
          >
            <Globe className="w-5 h-5" />
            {loading ? "Opening browser…" : "Continue with Google"}
          </Button>

          {error && (
            <div className="mt-4 p-3 rounded-lg bg-destructive/10 border border-destructive/20 text-sm text-destructive">
              {error}
            </div>
          )}

          <div className="mt-6 flex items-start gap-2 text-xs text-muted-foreground">
            <Lock className="w-3.5 h-3.5 mt-0.5 shrink-0" />
            <p>
              Ragamail uses Google OAuth 2.0. We never store your password. Refresh tokens are
              encrypted in your OS keychain.
            </p>
          </div>
        </div>

        {/* Requirements */}
        {!error && (
          <div className="mt-4 text-center text-xs text-muted-foreground/60">
            Requires <code className="font-mono">RAG_CLIENT_ID</code> &amp;{" "}
            <code className="font-mono">RAG_CLIENT_SECRET</code> env vars
          </div>
        )}
      </div>
    </div>
  );
}
