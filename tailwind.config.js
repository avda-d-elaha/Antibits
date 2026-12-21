/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        app: "var(--bg-app)",
        activity: "var(--bg-activity-bar)",
        sidebar: "var(--bg-sidebar)",
        panel: {
          primary: "var(--bg-panel-primary)",
          secondary: "var(--bg-panel-secondary)",
          elevated: "var(--bg-elevated)",
        },
        border: {
          subtle: "var(--border-subtle)",
          focus: "var(--border-focus)",
        },
        hover: "var(--bg-hover)",
        fg: {
          primary: "var(--text-primary)",
          secondary: "var(--text-secondary)",
          muted: "var(--text-muted)",
        },
        accent: {
          DEFAULT: "var(--accent)",
          muted: "var(--accent-muted)",
        },
        status: {
          success: "var(--status-success)",
          warning: "var(--status-warning)",
          error: "var(--status-error)",
          info: "var(--status-info)",
        },
      },
      fontFamily: {
        sans: ["var(--font-sans)"],
        mono: ["var(--font-mono)"],
      },
      fontSize: {
        app: ["var(--font-size-app)", { lineHeight: "1.45" }],
        secondary: ["12px", { lineHeight: "1.4" }],
        section: ["14px", { lineHeight: "1.4" }],
        page: ["20px", { lineHeight: "1.3" }],
        code: ["var(--font-size-code)", { lineHeight: "1.55" }],
      },
      transitionDuration: {
        fast: "120ms",
        ui: "160ms",
      },
    },
  },
  plugins: [],
};
