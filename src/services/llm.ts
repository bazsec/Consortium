/**
 * llm.ts — Thin orchestration layer
 * 
 * This file is the main entry point for all LLM interactions.
 * It routes requests to the correct provider and handles post-processing.
 * 
 * Individual providers live in ./providers/
 * System prompts live in ./systemPrompts.ts
 * Utilities (image gen, web search, code extraction) live in ./llmUtils.ts
 */

import { Message, LoreEntry, Chat } from '../store/useStore';
import { callGemini, callOpenAI, callAnthropic, callGrok, callTogether, callDeepSeek } from './providers';
import { extractCodeFiles, generateImage, performWebSearch } from './llmUtils';

// --- Type Exports ---

export interface LLMResponse {
    content: string;
    error?: string;
    imageUrl?: string;
    loreContent?: string;
    loreAuthor?: string;
    webSearchQuery?: string;
    usedStabilityAI?: boolean;
    codeFiles?: { name: string; content: string; language: string }[];
}

export interface LLMProvider {
    name: string;
    id: string;
    sendMessage: (messages: Message[], apiKey: string) => Promise<LLMResponse>;
}

// --- Re-exports for backward compatibility ---
export { shouldBotRespond, generateChatTitle } from './llmUtils';

// --- Main Router ---

export const sendMessageToLLM = async (
    providerId: string,
    messages: Message[],
    apiKey: string,
    modelId: string | undefined,
    userName: string,
    tavilyApiKey?: string,
    isChaosMode?: boolean,
    loreEntries?: LoreEntry[],
    isStoryMode?: boolean,
    userBio?: string,
    webSearchEnabled?: boolean,
    isAdviceMode?: boolean,
    stabilityApiKey?: string,
    imageGenerationEnabled?: boolean,
    isAdventureMode?: boolean,
    isDM?: boolean,
    characterData?: Chat['characterData'],
    isMysteryMode?: boolean,
    isCodeMode?: boolean
): Promise<LLMResponse> => {
    if (!apiKey) {
        return {
            content: '',
            error: `Please provide an API key for ${providerId} in settings.`,
        };
    }

    let response: LLMResponse = { content: '' };

    // Special handling for DeepSeek (native API)
    if (providerId === 'deepseek') {
        response = await callDeepSeek(messages, apiKey, modelId, userName, undefined, isChaosMode, loreEntries, isStoryMode, userBio, webSearchEnabled, isAdviceMode, stabilityApiKey, imageGenerationEnabled, isAdventureMode, isDM, characterData, isMysteryMode, isCodeMode);
        if (isCodeMode) extractCodeFiles(response);
        return response;
    }

    // Special handling for Llama (via Together AI)
    if (providerId === 'llama') {
        response = await callTogether(messages, apiKey, modelId, userName, undefined, isChaosMode, loreEntries, isStoryMode, userBio, webSearchEnabled, isAdviceMode, stabilityApiKey, imageGenerationEnabled, isAdventureMode, isDM, characterData, isMysteryMode, isCodeMode);
        if (isCodeMode) extractCodeFiles(response);
        return response;
    }

    // Extract imageUrl if it exists in the last message to pass it down
    const lastMessage = messages[messages.length - 1];
    const imageUrl = lastMessage?.imageUrl;

    // Standard Text Generation
    switch (providerId) {
        case 'gemini':
            response = await callGemini(messages, apiKey, modelId, userName, imageUrl, isChaosMode, loreEntries, isStoryMode, userBio, webSearchEnabled, isAdviceMode, stabilityApiKey, imageGenerationEnabled, isAdventureMode, isDM, characterData, isMysteryMode, isCodeMode);
            break;
        case 'gpt-4':
            response = await callOpenAI(messages, apiKey, modelId, userName, imageUrl, isChaosMode, loreEntries, isStoryMode, userBio, webSearchEnabled, isAdviceMode, stabilityApiKey, imageGenerationEnabled, isAdventureMode, isDM, characterData, isMysteryMode, isCodeMode);
            break;
        case 'claude-3':
            response = await callAnthropic(messages, apiKey, modelId, userName, imageUrl, isChaosMode, loreEntries, isStoryMode, userBio, webSearchEnabled, isAdviceMode, stabilityApiKey, imageGenerationEnabled, isAdventureMode, isDM, characterData, isMysteryMode, isCodeMode);
            break;
        case 'grok':
            response = await callGrok(messages, apiKey, modelId, userName, imageUrl, isChaosMode, loreEntries, isStoryMode, userBio, webSearchEnabled, isAdviceMode, stabilityApiKey, imageGenerationEnabled, isAdventureMode, isDM, characterData, isMysteryMode, isCodeMode);
            break;
        case 'together':
            response = await callTogether(messages, apiKey, modelId, userName, imageUrl, isChaosMode, loreEntries, isStoryMode, userBio, webSearchEnabled, isAdviceMode, stabilityApiKey, imageGenerationEnabled, isAdventureMode, isDM, characterData, isMysteryMode, isCodeMode);
            break;
        default:
            return { content: '', error: `Provider ${providerId} not implemented` };
    }

    // --- Post-processing ---

    // Check for [IMAGE: ...] tag
    if (response.content) {
        const imageMatch = response.content.match(/\[IMAGE:\s*(.+?)\]/i);
        if (imageMatch) {
            const prompt = imageMatch[1];
            response.content = response.content.replace(/\[IMAGE:\s*.+?\]/i, `\n\n*[Generated Image: ${prompt}]*`).trim();

            // Determine which key to use for image generation
            let keyToUse = apiKey;
            let imageProvider: string = providerId;
            if (providerId !== 'gpt-4' && providerId !== 'grok' && providerId !== 'gemini') {
                if (stabilityApiKey) {
                    keyToUse = stabilityApiKey;
                    imageProvider = 'stability';
                    response.usedStabilityAI = true;
                }
            }

            const generatedImageUrl = await generateImage(imageProvider, prompt, keyToUse);
            if (generatedImageUrl) {
                response.imageUrl = generatedImageUrl;
            } else {
                response.content += `\n\n(Note: Image generation failed or is not supported for ${providerId})`;
            }
        }

        // Check for [SEARCH: ...] tag
        const searchMatch = response.content.match(/\[SEARCH:\s*(.+?)\]/i);
        if (searchMatch) {
            // Truncate content to end at the search tag to prevent hallucinated follow-up text
            const searchTagIndex = response.content.indexOf(searchMatch[0]);
            response.content = response.content.substring(0, searchTagIndex + searchMatch[0].length);

            if (tavilyApiKey) {
                const query = searchMatch[1];
                const searchResults = await performWebSearch(query, tavilyApiKey);

                // Recursive call: Feed search results back to the bot
                const searchContext = [
                    ...messages,
                    {
                        id: crypto.randomUUID(),
                        role: 'assistant' as const,
                        content: response.content,
                        model: providerId,
                        timestamp: Date.now()
                    },
                    {
                        id: crypto.randomUUID(),
                        role: 'user' as const,
                        content: `[System]: Here are the search results for "${query}":\n\n${searchResults}\n\nPlease synthesize this information into your final answer.`,
                        model: 'system',
                        timestamp: Date.now()
                    }
                ];

                const finalResponse = await sendMessageToLLM(providerId, searchContext, apiKey, modelId, userName, tavilyApiKey, isChaosMode, loreEntries, isStoryMode, userBio, webSearchEnabled, isAdviceMode, stabilityApiKey, imageGenerationEnabled);
                response = finalResponse;
                response.webSearchQuery = query;
            } else {
                response.content += "\n\n(Web search is disabled or API key is missing)";
            }
        }

        // Check for [LORE: ...] tag
        const loreMatch = response.content.match(/\[LORE:\s*(.+?)\]/i);
        if (loreMatch) {
            const loreContent = loreMatch[1];
            response.content = response.content.replace(/\[LORE:\s*.+?\]/i, '').trim();
            response.loreContent = loreContent;
            response.loreAuthor = providerId;
        }

        // Check for FILE tags (Code Mode extraction)
        if (isCodeMode) {
            extractCodeFiles(response);
        }
    }

    return response;
};
