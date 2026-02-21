
import { Message, LoreEntry, Chat } from '../../store/useStore';
import { LLMResponse } from '../llm';
import { getSystemPrompt } from '../systemPrompts';

export async function callDeepSeek(messages: Message[], apiKey: string, modelId: string = 'deepseek-chat', userName: string, _imageUrl?: string, isChaosMode?: boolean, loreEntries?: LoreEntry[], isStoryMode?: boolean, userBio?: string, webSearchEnabled?: boolean, isAdviceMode?: boolean, stabilityApiKey?: string, imageGenerationEnabled?: boolean, isAdventureMode?: boolean, isDM?: boolean, characterData?: Chat['characterData'], isMysteryMode?: boolean, isCodeMode?: boolean): Promise<LLMResponse> {

    // Auto-correct legacy Together AI model ID to DeepSeek native API model ID
    if (modelId.includes('deepseek-ai/') || modelId.includes('/')) {
        modelId = 'deepseek-chat';
    }

    try {
        const systemPrompt = getSystemPrompt(userName, 'deepseek', isChaosMode, loreEntries, isStoryMode, userBio, webSearchEnabled, isAdviceMode, stabilityApiKey, imageGenerationEnabled, isAdventureMode, isDM, characterData, isMysteryMode, isCodeMode);

        const deepseekMessages = messages.map(m => {
            const role = m.role === 'user' ? 'user' : (m.model === 'deepseek' ? 'assistant' : 'user');
            let contentText = '';

            // Handle multimodal content (array of text/image objects)
            if (Array.isArray(m.content)) {
                // Extract only the text parts
                contentText = m.content
                    .filter((c: any) => c.type === 'text')
                    .map((c: any) => c.text)
                    .join('\n');
            } else {
                // Handle simple string content
                contentText = m.content || '';
            }

            if (role === 'user' && m.role !== 'user') {
                contentText = `[${m.model}]: ${contentText}`;
            } else if (role === 'user' && m.role === 'user') {
                contentText = `[${userName}]: ${contentText}`;
            }

            // DeepSeek V3 is text-only, so we ignore images and use string content
            return { role, content: contentText };
        });

        deepseekMessages.unshift({ role: 'system', content: systemPrompt });



        const response = await fetch('https://api.deepseek.com/chat/completions', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json',
                'Authorization': `Bearer ${apiKey}`
            },
            body: JSON.stringify({
                model: modelId,
                messages: deepseekMessages,
                max_tokens: 4000,
                temperature: 0.6
            })
        });

        const data = await response.json();



        if (!response.ok) {
            console.error('[DeepSeek] API Error:', data);
            return { content: '', error: data.error?.message || `Failed to fetch from DeepSeek (Status: ${response.status})` };
        }

        if (!data.choices || !data.choices[0] || !data.choices[0].message) {
            console.error('[DeepSeek] Invalid response structure:', data);
            return { content: '', error: 'Invalid response from DeepSeek API' };
        }

        return { content: data.choices[0].message.content };
    } catch (error) {
        console.error('[DeepSeek] Exception:', error);
        return { content: '', error: error instanceof Error ? error.message : 'Unknown error' };
    }
}
