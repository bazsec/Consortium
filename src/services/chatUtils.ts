/**
 * chatUtils.ts — Shared utilities for ChatInterface
 * 
 * Centralizes the bot ID → API key/model mapping logic that was
 * previously duplicated ~15 times across ChatInterface.tsx.
 */

// Bot metadata shared between ChatInterface and other components
export const BOT_METADATA = [
    { id: 'gemini', icon: './gemini.svg', modelKey: 'gemini' as const, displayName: 'Gemini' },
    { id: 'gpt-4', icon: './openai.svg', modelKey: 'openai' as const, displayName: 'ChatGPT' },
    { id: 'claude-3', icon: './claude.svg', modelKey: 'anthropic' as const, displayName: 'Claude' },
    { id: 'grok', icon: './grok.svg', modelKey: 'grok' as const, displayName: 'Grok' },
    { id: 'llama', icon: './meta.svg', modelKey: 'together' as const, displayName: 'Llama' },
    { id: 'deepseek', icon: './deepseek.svg', modelKey: 'deepseek' as const, displayName: 'DeepSeek' },
] as const;

// Map from bot ID (e.g., 'gpt-4') to the API key store key (e.g., 'openai')
const BOT_TO_KEY_MAP: Record<string, string> = {
    'gpt-4': 'openai',
    'claude-3': 'anthropic',
    'llama': 'together',
    // All other bot IDs map to themselves (gemini, grok, deepseek)
};

/**
 * Get the API key for a bot from the apiKeys store.
 * Replaces the repeated `botId === 'gpt-4' ? 'openai' : botId === 'claude-3' ? 'anthropic' : ...` pattern.
 */
export function getBotApiKey(botId: string, apiKeys: Record<string, string>): string {
    const storeKey = BOT_TO_KEY_MAP[botId] || botId;
    return apiKeys[storeKey] || '';
}

/**
 * Get the model ID for a bot from the modelIds store.
 */
export function getBotModelId(botId: string, modelIds: Record<string, string | undefined>): string | undefined {
    const storeKey = BOT_TO_KEY_MAP[botId] || botId;
    return modelIds[storeKey];
}

/**
 * Get friendly display name for a bot.
 */
export function getBotDisplayName(botId: string): string {
    return BOT_METADATA.find(b => b.id === botId)?.displayName || botId;
}
