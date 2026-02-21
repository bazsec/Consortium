
import { Message, LoreEntry, Chat } from '../../store/useStore';
import { LLMResponse } from '../llm';
import { getSystemPrompt } from '../systemPrompts';
import { urlToBase64 } from '../llmUtils';

export async function callAnthropic(messages: Message[], apiKey: string, modelId: string = 'claude-3-haiku-20240307', userName: string, _imageUrl?: string, isChaosMode?: boolean, loreEntries?: LoreEntry[], isStoryMode?: boolean, userBio?: string, webSearchEnabled?: boolean, isAdviceMode?: boolean, stabilityApiKey?: string, imageGenerationEnabled?: boolean, isAdventureMode?: boolean, isDM?: boolean, characterData?: Chat['characterData'], isMysteryMode?: boolean, isCodeMode?: boolean): Promise<LLMResponse> {
    try {
        const systemPrompt = getSystemPrompt(userName, 'claude-3', isChaosMode, loreEntries, isStoryMode, userBio, webSearchEnabled, isAdviceMode, stabilityApiKey, imageGenerationEnabled, isAdventureMode, isDM, characterData, isMysteryMode, isCodeMode);

        const anthropicMessages = await Promise.all(messages.map(async m => {
            const role = m.role === 'user' ? 'user' : (m.model === 'claude-3' ? 'assistant' : 'user');
            let contentText = m.content;

            if (role === 'user' && m.role !== 'user') {
                contentText = `[${m.model}]: ${contentText}`;
            } else if (role === 'user' && m.role === 'user') {
                contentText = `[${userName}]: ${contentText}`;
            }

            const content: any[] = [{ type: "text", text: contentText }];

            // Anthropic only allows images in 'user' messages
            if (m.imageUrl && role === 'user') {
                const base64Image = await urlToBase64(m.imageUrl);
                if (base64Image) {
                    content.push({
                        type: "image",
                        source: {
                            type: "base64",
                            media_type: base64Image.mimeType,
                            data: base64Image.data
                        }
                    });
                }
            }

            return { role, content };
        }));

        const response = await fetch('https://api.anthropic.com/v1/messages', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json',
                'x-api-key': apiKey,
                'anthropic-version': '2023-06-01',
                'anthropic-dangerous-direct-browser-access': 'true'
            },
            body: JSON.stringify({
                model: modelId,
                max_tokens: 1024,
                messages: anthropicMessages,
                system: systemPrompt
            })
        });

        const data = await response.json();

        if (!response.ok) {
            return { content: '', error: data.error?.message || 'Failed to fetch from Anthropic' };
        }

        return { content: data.content[0].text };
    } catch (error) {
        return { content: '', error: error instanceof Error ? error.message : 'Unknown error' };
    }
}
