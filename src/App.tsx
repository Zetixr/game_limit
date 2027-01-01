import "./App.css";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

interface GameEntry {
  exe_name: string;
  exe_path: string;
}

interface StatusResponse {
  initialized: boolean;
  date: string;
  daily_limit_minutes: number;
  seconds_played: number;
  games: GameEntry[];
}

function formatTime(totalSeconds: number): string {
  const h = Math.floor(totalSeconds / 3600);
  const m = Math.floor((totalSeconds % 3600) / 60);
  const s = totalSeconds % 60;
  return [h, m, s].map((v) => String(v).padStart(2, "0")).join(":");
}

export default function App() {
  const [status, setStatus] = useState<StatusResponse | null>(null);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");

  // Первичная настройка
  const [initLimit, setInitLimit] = useState(60);
  const [initPassword, setInitPassword] = useState("");

  // Добавление игры
  const [exePath, setExePath] = useState("");

  // Смена лимита по паролю
  const [adminPassword, setAdminPassword] = useState("");
  const [newLimit, setNewLimit] = useState(60);

  async function refreshStatus() {
    try {
      const res = await invoke<StatusResponse>("get_status");
      setStatus(res);
      if (res.initialized) {
        setNewLimit(res.daily_limit_minutes);
      }
    } catch (e) {
      setError(String(e));
    }
  }

  useEffect(() => {
    refreshStatus();
    const id = setInterval(refreshStatus, 5000);
    return () => clearInterval(id);
  }, []);

  async function handleInit(e: React.FormEvent) {
    e.preventDefault();
    setError("");
    setMessage("");
    try {
      await invoke("init_app", {
        dailyLimitMinutes: Number(initLimit),
        adminPassword: initPassword,
      });
      setInitPassword("");
      setMessage("Приложение настроено.");
      await refreshStatus();
    } catch (e) {
      setError(String(e));
    }
  }

  async function handleAddGame(e: React.FormEvent) {
    e.preventDefault();
    setError("");
    setMessage("");
    try {
      const added = await invoke<GameEntry>("add_game", { exePath });
      setExePath("");
      setMessage(`Добавлено: ${added.exe_name}`);
      await refreshStatus();
    } catch (e) {
      setError(String(e));
    }
  }
  const [limitInput, setLimitInput] = useState("60");
  async function handleSetLimit(e: React.FormEvent) {
    e.preventDefault();
    setError("");
    setMessage("");
    try {
      await invoke("set_daily_limit", {
        adminPassword,
        newLimitMinutes: Number(newLimit),
      });
      setAdminPassword("");
      setMessage("Дневной лимит обновлён.");
      await refreshStatus();
    } catch (e) {
      setError(String(e));
    }
  }

  if (!status) {
    return <div className="p-6 text-sm text-neutral-300">Загрузка статуса...</div>;
  }

  const limitSeconds = status.daily_limit_minutes * 60;
  const percent = limitSeconds > 0 ? Math.min(100, Math.round((status.seconds_played / limitSeconds) * 100)) : 0;

  return (
    <div className="min-h-screen bg-neutral-950 text-neutral-100 p-6 space-y-6">
      <div className="flex items-center justify-between border-b border-neutral-800 pb-4">
        <div>
          <h1 className="text-xl font-semibold">Game Limiter</h1>
          <p className="text-xs text-neutral-400">Дата: {status.date}</p>
        </div>
        <button
          onClick={refreshStatus}
          className="px-3 py-1.5 text-sm rounded bg-neutral-800 hover:bg-neutral-700"
        >
          Обновить
        </button>
      </div>

      {error && (
        <div className="p-3 rounded bg-red-950/70 border border-red-800 text-red-200 text-sm">
          {error}
        </div>
      )}
      {message && (
        <div className="p-3 rounded bg-emerald-950/70 border border-emerald-800 text-emerald-200 text-sm">
          {message}
        </div>
      )}

      {!status.initialized ? (
        <form onSubmit={handleInit} className="max-w-md space-y-4 bg-neutral-900 p-5 rounded-xl border border-neutral-800">
          <h2 className="text-base font-medium">Первичная настройка</h2>
          <label className="block space-y-1 text-sm">
            <span className="text-neutral-400">Лимит в день (минут)</span>
            <input
  type="text"
  inputMode="numeric"
  value={limitInput}
  onChange={(e) => {
    const digitsOnly = e.target.value.replace(/\D+/g, "");
    const normalized = digitsOnly === "" ? "" : String(Number(digitsOnly));
    setLimitInput(normalized);
  }}
  onBlur={() => {
    if (!limitInput || Number(limitInput) < 1) {
      setLimitInput("60");
    }
  }}
  className="w-full px-3 py-2 rounded bg-neutral-950 border border-neutral-800 text-neutral-100"
/>
          </label>
          <label className="block space-y-1 text-sm">
            <span className="text-neutral-400">Пароль Admin</span>
            <input
              type="password"
              value={initPassword}
              onChange={(e) => setInitPassword(e.target.value)}
              className="w-full px-3 py-2 rounded bg-neutral-950 border border-neutral-700"
              required
            />
          </label>
          <button
            type="submit"
            className="w-full py-2 rounded bg-indigo-600 hover:bg-indigo-500 font-medium text-sm"
          >
            Сохранить и запустить
          </button>
        </form>
      ) : (
        <div className="grid gap-6 md:grid-cols-2">
          <section className="bg-neutral-900 p-5 rounded-xl border border-neutral-800 space-y-4">
            <div className="flex items-baseline justify-between">
              <h2 className="text-base font-medium">Прогресс за сегодня</h2>
              <span className="text-sm text-neutral-400">Лимит: {status.daily_limit_minutes} мин</span>
            </div>
            <div className="text-3xl font-mono">
              {formatTime(status.seconds_played)}
            </div>
            <div className="w-full h-2.5 bg-neutral-800 rounded-full overflow-hidden">
              <div
                className="h-full bg-indigo-500 transition-all"
                style={{ width: `${percent}%` }}
              />
            </div>
            <div className="text-xs text-neutral-400">{percent}% лимита</div>

            <form onSubmit={handleAddGame} className="pt-2 space-y-2">
              <label className="block text-sm text-neutral-400">Путь к .exe игры</label>
              <div className="flex gap-2">
                <input
                  type="text"
                  placeholder="C:\Games\Game\game.exe"
                  value={exePath}
                  onChange={(e) => setExePath(e.target.value)}
                  className="flex-1 px-3 py-2 rounded bg-neutral-950 border border-neutral-700 text-sm"
                />
                <button
                  type="submit"
                  className="px-4 py-2 rounded bg-indigo-600 hover:bg-indigo-500 text-sm font-medium"
                >
                  Добавить
                </button>
              </div>
            </form>

            <div className="space-y-2 pt-2">
              <h3 className="text-sm text-neutral-400">Отслеживаемые игры ({status.games.length})</h3>
              {status.games.length === 0 ? (
                <p className="text-xs text-neutral-500">Пока ничего не добавлено.</p>
              ) : (
                <ul className="space-y-1.5 text-sm">
                  {status.games.map((g) => (
                    <li key={g.exe_path} className="px-3 py-2 rounded bg-neutral-950 border border-neutral-800">
                      <div className="font-medium">{g.exe_name}</div>
                      <div className="text-xs text-neutral-500 truncate">{g.exe_path}</div>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          </section>

          <section className="bg-neutral-900 p-5 rounded-xl border border-neutral-800 space-y-4">
            <h2 className="text-base font-medium">Изменить лимит (Admin)</h2>
            <form onSubmit={handleSetLimit} className="space-y-3">
              <label className="block space-y-1 text-sm">
                <span className="text-neutral-400">Новый лимит (минут)</span>
                <input
                  type="number"
                  min={1}
                  value={newLimit}
                  onChange={(e) => setNewLimit(Number(e.target.value))}
                  className="w-full px-3 py-2 rounded bg-neutral-950 border border-neutral-700"
                />
              </label>
              <label className="block space-y-1 text-sm">
                <span className="text-neutral-400">Пароль Admin</span>
                <input
                  type="password"
                  value={adminPassword}
                  onChange={(e) => setAdminPassword(e.target.value)}
                  className="w-full px-3 py-2 rounded bg-neutral-950 border border-neutral-700"
                  required
                />
              </label>
              <button
                type="submit"
                className="w-full py-2 rounded bg-neutral-800 hover:bg-neutral-700 text-sm font-medium"
              >
                Обновить лимит
              </button>
            </form>
          </section>
        </div>
      )}
    </div>
  );
}