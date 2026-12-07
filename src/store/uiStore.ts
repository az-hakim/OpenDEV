import { create } from "zustand";
import type { ThemePreference } from "@/bindings";

interface UiState {
  searchQuery: string;
  setSearchQuery: (query: string) => void;
  theme: ThemePreference;
  setTheme: (theme: ThemePreference) => void;
  logServiceFilter: string | null;
  setLogServiceFilter: (serviceId: string | null) => void;
}

export const useUiStore = create<UiState>((set) => ({
  searchQuery: "",
  setSearchQuery: (searchQuery) => set({ searchQuery }),
  theme: "dark",
  setTheme: (theme) => set({ theme }),
  logServiceFilter: null,
  setLogServiceFilter: (logServiceFilter) => set({ logServiceFilter }),
}));
