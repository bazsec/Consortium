import { create } from 'zustand';
import { persist } from 'zustand/middleware';

export interface Message {
    id: string;
    role: 'user' | 'assistant';
    content: string;
    model: string;
    timestamp: number;
    imageUrl?: string;
    isLoreUpdate?: boolean;
    webSearchQuery?: string;
    usedStabilityAI?: boolean;
}

export interface CodeFile {
    name: string;
    content: string;
    language: string;
}

export interface Chat {
    id: string;
    title: string;
    messages: Message[];
    pinned: boolean;
    enabledBots: string[];
    autoMode: boolean;
    storyMode: boolean;
    chaosMode: boolean;
    mysteryMode: boolean;
    adviceMode?: boolean;
    debateMode?: boolean;
    adventureMode?: boolean;
    codeMode?: boolean;
    dmBotId?: string;
    characterData?: {
        name: string;
        race: string;
        class: string;
        level: number;
        stats: { str: number; dex: number; con: number; int: number; wis: number; cha: number };
        inventory: string;
        spells: string;
        notes: string;
    };
    debateState?: {
        isActive: boolean;
        topic: string;
        botId1: string | null; // Proponent
        bot1Position: string; // e.g. "Playstation"
        botId2: string | null; // Opponent
        bot2Position: string; // e.g. "Xbox"
        round: number; // 0=Setup, 1=Opening, 2=Rebuttal, 3=Closing, 4=Voting, 5=Finished
        currentTurn: string | null;
        votes: Array<{ judgeId: string; winnerId: string; score: number; reason: string }>;
    };
    createdAt: number;
    updatedAt: number;
    codeFiles?: CodeFile[];
}

export interface LoreEntry {
    id: string;
    content: string;
    author: string; // Which bot wrote it
    timestamp: number;
    sourceChat?: string; // Optional reference to chat ID
}

interface AppState {
    // Settings
    apiKeys: {
        gemini: string;
        openai: string;
        anthropic: string;
        grok: string;
        together: string;
        tavily: string;
        stability: string;
        deepseek: string;
    };
    theme: 'light' | 'dark';
    toggleTheme: () => void;
    modelIds: {
        gemini: string;
        openai: string;
        anthropic: string;
        grok: string;
        together: string;
        deepseek: string;
    };
    userName: string;
    setApiKey: (provider: keyof AppState['apiKeys'], key: string) => void;
    setModelId: (provider: keyof AppState['modelIds'], id: string) => void;
    setUserName: (name: string) => void;
    userBio: string;
    setUserBio: (bio: string) => void;
    defaultCharacterData?: Chat['characterData'];
    setDefaultCharacterData: (data: Chat['characterData']) => void;

    // Chats
    chats: Chat[];
    currentChatId: string | null;
    createChat: () => void;
    deleteChat: (id: string) => void;
    selectChat: (id: string) => void;
    updateChat: (id: string, updates: Partial<Chat>) => void;
    addMessage: (chatId: string, message: Message) => void;
    editMessage: (chatId: string, messageId: string, newContent: string) => void;
    deleteMessagesAfter: (chatId: string, messageId: string) => void;
    togglePinChat: (id: string) => void;
    toggleBotInChat: (chatId: string, botId: string) => void;
    toggleAutoMode: (chatId: string) => void;
    toggleStoryMode: (chatId: string) => void;
    toggleChaosMode: (chatId: string) => void;
    toggleMysteryMode: (chatId: string) => void;
    toggleAdviceMode: (chatId: string) => void;
    toggleDebateMode: (chatId: string) => void;
    updateDebateState: (chatId: string, updates: Partial<Chat['debateState']>) => void;
    toggleAdventureMode: (chatId: string, dmBotId?: string) => void;
    toggleCodeMode: (chatId: string) => void;
    updateCodeFile: (chatId: string, fileName: string, content: string, language: string) => void;
    deleteCodeFile: (chatId: string, fileName: string) => void;

    // Lore Book
    loreBook: LoreEntry[];
    addLoreEntry: (content: string, author: string, sourceChat?: string) => void;
    deleteLoreEntry: (id: string) => void;
    clearLore: () => void;
    deleteImage: (imageUrl: string) => void;
    loreBookEnabled: boolean;
    toggleLoreBook: () => void;
    showLoreUpdates: boolean;
    toggleLoreUpdates: () => void;

    webSearchEnabled: boolean;
    toggleWebSearch: () => void;

    imageGenerationEnabled: boolean;
    toggleImageGeneration: () => void;

    // UI
    isSettingsOpen: boolean;
    setSettingsOpen: (isOpen: boolean) => void;

    isSidebarOpen: boolean;
    toggleSidebar: () => void;

    // Onboarding
    hasCompletedOnboarding: boolean;
    completeOnboarding: () => void;
    resetOnboarding: () => void;
}

const safeUUID = () => {
    if (typeof crypto !== 'undefined' && crypto.randomUUID) {
        return crypto.randomUUID();
    }
    return Date.now().toString(36) + Math.random().toString(36).substring(2);
};

export const useStore = create<AppState>()(
    persist<AppState, [], [], Partial<AppState>>(
        (set) => ({
            // Settings
            apiKeys: {
                gemini: '',
                openai: '',
                anthropic: '',
                grok: '',
                together: '',
                tavily: '',
                stability: '',
                deepseek: '',
            },
            modelIds: {
                gemini: 'gemini-1.5-flash',
                openai: 'gpt-4o-mini',
                anthropic: 'claude-3-haiku-20240307',
                grok: 'grok-beta',
                together: 'meta-llama/Meta-Llama-3.1-8B-Instruct-Turbo',
                deepseek: 'deepseek-chat',
            },
            userName: 'User',
            setApiKey: (provider, key) =>
                set((state) => ({ apiKeys: { ...state.apiKeys, [provider]: key } })),
            setModelId: (provider, id) =>
                set((state) => ({ modelIds: { ...state.modelIds, [provider]: id } })),
            setUserName: (name) => set({ userName: name }),
            userBio: '',
            setUserBio: (bio) => set({ userBio: bio }),

            // Theme
            theme: 'dark',
            toggleTheme: () => set((state) => ({ theme: state.theme === 'dark' ? 'light' : 'dark' })),

            chats: [],
            currentChatId: null,
            createChat: () => set((state) => {
                const newChat: Chat = {
                    id: crypto.randomUUID(),
                    title: 'New Chat',
                    messages: [],
                    pinned: false,
                    enabledBots: ['gemini', 'gpt-4', 'claude-3', 'grok', 'llama', 'deepseek'],
                    autoMode: false,
                    storyMode: false,
                    chaosMode: false,
                    mysteryMode: false,
                    adviceMode: false,
                    debateMode: false,
                    adventureMode: false,
                    codeMode: false,
                    createdAt: Date.now(),
                    updatedAt: Date.now(),
                    characterData: state.defaultCharacterData,
                    codeFiles: []
                };
                return {
                    chats: [newChat, ...state.chats],
                    currentChatId: newChat.id
                };
            }),
            setDefaultCharacterData: (data) => set({ defaultCharacterData: data }),
            deleteChat: (id) =>
                set((state) => ({
                    chats: state.chats.filter((c) => c.id !== id),
                    currentChatId: state.currentChatId === id ? null : state.currentChatId,
                })),
            selectChat: (id) => set({ currentChatId: id }),
            updateChat: (id, updates) =>
                set((state) => ({
                    chats: state.chats.map((c) =>
                        c.id === id ? { ...c, ...updates, updatedAt: Date.now() } : c
                    ),
                })),
            addMessage: (chatId, message) =>
                set((state) => ({
                    chats: state.chats.map((c) =>
                        c.id === chatId
                            ? {
                                ...c,
                                messages: [...c.messages, message],
                                updatedAt: Date.now(),
                            }
                            : c
                    ),
                })),
            editMessage: (chatId, messageId, newContent) =>
                set((state) => ({
                    chats: state.chats.map((c) =>
                        c.id === chatId
                            ? {
                                ...c,
                                messages: c.messages.map((m) =>
                                    m.id === messageId ? { ...m, content: newContent } : m
                                ),
                                updatedAt: Date.now(),
                            }
                            : c
                    ),
                })),
            toggleAdviceMode: (chatId) => set((state) => ({
                chats: state.chats.map((chat) =>
                    chat.id === chatId
                        ? {
                            ...chat,
                            adviceMode: !chat.adviceMode,
                            autoMode: !chat.adviceMode ? false : chat.autoMode,
                            storyMode: !chat.adviceMode ? false : chat.storyMode,
                            chaosMode: !chat.adviceMode ? false : chat.chaosMode,
                            mysteryMode: false,
                            debateMode: false,
                            codeMode: false,
                            updatedAt: Date.now()
                        }
                        : chat
                )
            })),
            toggleDebateMode: (chatId) => set((state) => ({
                chats: state.chats.map((chat) =>
                    chat.id === chatId
                        ? {
                            ...chat,
                            debateMode: !chat.debateMode,
                            debateState: !chat.debateMode ? {
                                isActive: true,
                                topic: '',
                                botId1: null,
                                bot1Position: '',
                                botId2: null,
                                bot2Position: '',
                                round: 0,
                                currentTurn: null,
                                votes: []
                            } : undefined,
                            autoMode: false,
                            storyMode: false,
                            chaosMode: false,
                            mysteryMode: false,
                            adviceMode: false,
                            codeMode: false,
                            updatedAt: Date.now()
                        }
                        : chat
                )
            })),
            updateDebateState: (chatId, updates) => set((state) => ({
                chats: state.chats.map((chat) =>
                    chat.id === chatId && chat.debateState
                        ? {
                            ...chat,
                            debateState: { ...chat.debateState, ...updates },
                            updatedAt: Date.now()
                        }
                        : chat
                )
            })),
            deleteMessagesAfter: (chatId, messageId) =>
                set((state) => ({
                    chats: state.chats.map((c) => {
                        if (c.id !== chatId) return c;
                        const index = c.messages.findIndex((m) => m.id === messageId);
                        if (index === -1) return c;
                        return {
                            ...c,
                            messages: c.messages.slice(0, index + 1),
                            updatedAt: Date.now(),
                        };
                    }),
                })),
            togglePinChat: (id) =>
                set((state) => ({
                    chats: state.chats.map((c) =>
                        c.id === id ? { ...c, pinned: !c.pinned } : c
                    ),
                })),
            toggleBotInChat: (chatId, botId) =>
                set((state) => ({
                    chats: state.chats.map((c) => {
                        if (c.id !== chatId) return c;
                        const isEnabled = c.enabledBots.includes(botId);
                        return {
                            ...c,
                            enabledBots: isEnabled
                                ? c.enabledBots.filter((id) => id !== botId)
                                : [...c.enabledBots, botId],
                            updatedAt: Date.now(),
                        };
                    }),
                })),
            toggleAutoMode: (chatId) =>
                set((state) => ({
                    chats: state.chats.map((c) =>
                        c.id === chatId ? { ...c, autoMode: !c.autoMode, storyMode: false, chaosMode: false, mysteryMode: false, adviceMode: false, debateMode: false, codeMode: false } : c
                    ),
                })),
            toggleStoryMode: (chatId) =>
                set((state) => ({
                    chats: state.chats.map((c) =>
                        c.id === chatId ? { ...c, storyMode: !c.storyMode, autoMode: false, chaosMode: false, mysteryMode: false, adviceMode: false, debateMode: false, codeMode: false } : c
                    ),
                })),
            toggleChaosMode: (chatId) =>
                set((state) => ({
                    chats: state.chats.map((c) =>
                        c.id === chatId ? { ...c, chaosMode: !c.chaosMode, autoMode: false, storyMode: false, mysteryMode: false, adviceMode: false, debateMode: false, codeMode: false } : c
                    ),
                })),
            toggleMysteryMode: (chatId) =>
                set((state) => ({
                    chats: state.chats.map((c) =>
                        c.id === chatId ? { ...c, mysteryMode: !c.mysteryMode, autoMode: false, storyMode: false, chaosMode: false, adviceMode: false, debateMode: false, codeMode: false } : c
                    ),
                })),
            toggleAdventureMode: (chatId, dmBotId) =>
                set((state) => ({
                    chats: state.chats.map((c) =>
                        c.id === chatId ? {
                            ...c,
                            adventureMode: !c.adventureMode,
                            dmBotId: dmBotId,
                            autoMode: false,
                            storyMode: false,
                            chaosMode: false,
                            mysteryMode: false,
                            adviceMode: false,
                            debateMode: false,
                            codeMode: false
                        } : c
                    ),
                })),
            toggleCodeMode: (chatId) =>
                set((state) => ({
                    chats: state.chats.map((c) =>
                        c.id === chatId ? {
                            ...c,
                            codeMode: !c.codeMode,
                            autoMode: false,
                            storyMode: false,
                            chaosMode: false,
                            mysteryMode: false,
                            adviceMode: false,
                            debateMode: false,
                            adventureMode: false,
                            codeFiles: !c.codeMode && (!c.codeFiles || c.codeFiles.length === 0) ? [] : c.codeFiles // Initialize if undefined
                        } : c
                    ),
                })),
            updateCodeFile: (chatId, fileName, content, language) =>
                set((state) => ({
                    chats: state.chats.map((c) => {
                        if (c.id !== chatId) return c;

                        const files = c.codeFiles || [];
                        const existingFileIndex = files.findIndex(f => f.name === fileName);

                        let newFiles;
                        if (existingFileIndex >= 0) {
                            newFiles = [...files];
                            newFiles[existingFileIndex] = { name: fileName, content, language };
                        } else {
                            newFiles = [...files, { name: fileName, content, language }];
                        }

                        return { ...c, codeFiles: newFiles };
                    }),
                })),
            deleteCodeFile: (chatId, fileName) =>
                set((state) => ({
                    chats: state.chats.map((c) => {
                        if (c.id !== chatId) return c;
                        return {
                            ...c,
                            codeFiles: (c.codeFiles || []).filter(f => f.name !== fileName)
                        };
                    })
                })),


            deleteImage: (imageUrl) =>
                set((state) => ({
                    chats: state.chats.map((c) => ({
                        ...c,
                        messages: c.messages.map((m) =>
                            m.imageUrl === imageUrl ? { ...m, imageUrl: undefined } : m
                        ),
                    })),
                })),

            loreBookEnabled: true,
            toggleLoreBook: () => set((state) => ({ loreBookEnabled: !state.loreBookEnabled })),
            showLoreUpdates: true,
            toggleLoreUpdates: () => set((state) => ({ showLoreUpdates: !state.showLoreUpdates })),

            webSearchEnabled: true,
            toggleWebSearch: () => set((state) => ({ webSearchEnabled: !state.webSearchEnabled })),

            imageGenerationEnabled: true,
            toggleImageGeneration: () => set((state) => ({ imageGenerationEnabled: !state.imageGenerationEnabled })),

            // Lore Book
            loreBook: [],
            addLoreEntry: (content, author, chatId) => set((state) => ({
                loreBook: [
                    {
                        id: safeUUID(),
                        content,
                        author,
                        timestamp: Date.now(),
                        sourceChat: chatId,
                    },
                    ...state.loreBook,
                ]
            })),
            deleteLoreEntry: (id) => set((state) => ({
                loreBook: state.loreBook.filter((entry) => entry.id !== id)
            })),
            clearLore: () => set({ loreBook: [] }),

            isSettingsOpen: false,
            setSettingsOpen: (isOpen) => set({ isSettingsOpen: isOpen }),

            isSidebarOpen: true,
            toggleSidebar: () => set((state) => ({ isSidebarOpen: !state.isSidebarOpen })),

            // Onboarding
            hasCompletedOnboarding: false,
            completeOnboarding: () => set({ hasCompletedOnboarding: true }),
            resetOnboarding: () => set({ hasCompletedOnboarding: false }),
        }),
        {
            name: 'consortium-storage',
            merge: (persistedState: any, currentState: any) => ({
                ...currentState,
                ...persistedState,
                // Deep merge apiKeys and modelIds so new provider defaults aren't lost
                apiKeys: { ...currentState.apiKeys, ...(persistedState?.apiKeys || {}) },
                modelIds: { ...currentState.modelIds, ...(persistedState?.modelIds || {}) },
            }),
            partialize: (state) => ({
                apiKeys: state.apiKeys,
                modelIds: state.modelIds,
                userName: state.userName,
                userBio: state.userBio,
                chats: state.chats,
                loreBook: state.loreBook,
                loreBookEnabled: state.loreBookEnabled,
                showLoreUpdates: state.showLoreUpdates,
                webSearchEnabled: state.webSearchEnabled,
                imageGenerationEnabled: state.imageGenerationEnabled,
                hasCompletedOnboarding: state.hasCompletedOnboarding,
                theme: state.theme,
                defaultCharacterData: state.defaultCharacterData,
            }),
        }
    )
);
