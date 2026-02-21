
import { Message, LoreEntry, Chat } from '../../store/useStore';
import { LLMResponse } from '../llm';
import { getSystemPrompt } from '../systemPrompts';

export async function callGrok(messages: Message[], apiKey: string, modelId: string = 'grok-beta', userName: string, _imageUrl?: string, isChaosMode?: boolean, loreEntries?: LoreEntry[], isStoryMode?: boolean, userBio?: string, webSearchEnabled?: boolean, isAdviceMode?: boolean, stabilityApiKey?: string, imageGenerationEnabled?: boolean, isAdventureMode?: boolean, isDM?: boolean, characterData?: Chat['characterData'], isMysteryMode?: boolean, isCodeMode?: boolean): Promise<LLMResponse> {
    try {
        const systemPrompt = getSystemPrompt(userName, 'grok', isChaosMode, loreEntries, isStoryMode, userBio, webSearchEnabled, isAdviceMode, stabilityApiKey, imageGenerationEnabled, isAdventureMode, isDM, characterData, isMysteryMode, isCodeMode);

        const grokMessages = messages.map(m => {
            const role = m.role === 'user' ? 'user' : (m.model === 'grok' ? 'assistant' : 'user');
            let contentText = m.content;

            if (role === 'user' && m.role !== 'user') {
                contentText = `[${m.model}]: ${contentText}`;
            } else if (role === 'user' && m.role === 'user') {
                contentText = `[${userName}]: ${contentText}`;
            }

            const content: any[] = [{ type: "text", text: contentText }];

            if (m.imageUrl) {
                content.push({
                    type: "image_url",
                    image_url: {
                        url: m.imageUrl
                    }
                });
            }

            return { role, content };
        });

        grokMessages.unshift({ role: 'system', content: [{ type: "text", text: systemPrompt }] });

        const response = await fetch('https://api.x.ai/v1/chat/completions', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json',
                'Authorization': `Bearer ${apiKey}`
            },
            body: JSON.stringify({
                model: modelId,
                messages: grokMessages,
            })
        });

        const data = await response.json();

        if (!response.ok) {
            return { content: '', error: data.error?.message || 'Failed to fetch from Grok' };
        }

        return { content: data.choices[0].message.content };
    } catch (error) {
        return { content: '', error: error instanceof Error ? error.message : 'Unknown error' };
    }
}
