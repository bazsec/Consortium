
import { Message, LoreEntry, Chat } from '../../store/useStore';
import { LLMResponse } from '../llm';
import { getSystemPrompt } from '../systemPrompts';

export async function callTogether(messages: Message[], apiKey: string, modelId: string = 'meta-llama/Meta-Llama-3.1-8B-Instruct-Turbo', userName: string, _imageUrl?: string, isChaosMode?: boolean, loreEntries?: LoreEntry[], isStoryMode?: boolean, userBio?: string, webSearchEnabled?: boolean, isAdviceMode?: boolean, stabilityApiKey?: string, imageGenerationEnabled?: boolean, isAdventureMode?: boolean, isDM?: boolean, characterData?: Chat['characterData'], isMysteryMode?: boolean, isCodeMode?: boolean): Promise<LLMResponse> {
    try {
        const systemPrompt = getSystemPrompt(userName, 'llama', isChaosMode, loreEntries, isStoryMode, userBio, webSearchEnabled, isAdviceMode, stabilityApiKey, imageGenerationEnabled, isAdventureMode, isDM, characterData, isMysteryMode, isCodeMode);

        const togetherMessages = messages.map(m => {
            const role = m.role === 'user' ? 'user' : (m.model === 'llama' ? 'assistant' : 'user');
            let contentText = m.content;

            if (role === 'user' && m.role !== 'user') {
                contentText = `[${m.model}]: ${contentText}`;
            } else if (role === 'user' && m.role === 'user') {
                contentText = `[${userName}]: ${contentText}`;
            }

            return { role, content: contentText };
        });

        togetherMessages.unshift({ role: 'system', content: systemPrompt });

        const response = await fetch('https://api.together.xyz/v1/chat/completions', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json',
                'Authorization': `Bearer ${apiKey}`
            },
            body: JSON.stringify({
                model: modelId,
                messages: togetherMessages,
            })
        });

        const data = await response.json();

        if (!response.ok) {
            console.error('[Together AI] API Error:', data);
            return { content: '', error: data.error?.message || 'Failed to fetch from Together AI' };
        }

        return { content: data.choices[0].message.content };
    } catch (error) {
        console.error('[Together AI] Exception:', error);
        return { content: '', error: error instanceof Error ? error.message : 'Unknown error' };
    }
}
