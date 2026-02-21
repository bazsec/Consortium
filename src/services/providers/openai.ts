
import { Message, LoreEntry, Chat } from '../../store/useStore';
import { LLMResponse } from '../llm';
import { getSystemPrompt } from '../systemPrompts';

export async function callOpenAI(messages: Message[], apiKey: string, modelId: string = 'gpt-4o-mini', userName: string, _imageUrl?: string, isChaosMode?: boolean, loreEntries?: LoreEntry[], isStoryMode?: boolean, userBio?: string, webSearchEnabled?: boolean, isAdviceMode?: boolean, stabilityApiKey?: string, imageGenerationEnabled?: boolean, isAdventureMode?: boolean, isDM?: boolean, characterData?: Chat['characterData'], isMysteryMode?: boolean, isCodeMode?: boolean): Promise<LLMResponse> {
    try {

        const systemPrompt = getSystemPrompt(userName, 'gpt-4', isChaosMode, loreEntries, isStoryMode, userBio, webSearchEnabled, isAdviceMode, stabilityApiKey, imageGenerationEnabled, isAdventureMode, isDM, characterData, isMysteryMode, isCodeMode);

        const openAIMessages = messages.map(m => {
            const role = m.role === 'user' ? 'user' : (m.model === 'gpt-4' ? 'assistant' : 'user');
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

        openAIMessages.unshift({ role: 'system', content: [{ type: "text", text: systemPrompt }] });

        const response = await fetch('/api/openai/v1/chat/completions', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json',
                'Authorization': `Bearer ${apiKey}`
            },
            body: JSON.stringify({
                model: modelId,
                messages: openAIMessages,
            })
        });

        const data = await response.json();

        if (!response.ok) {
            console.error("callOpenAI Error Response:", data);
            return { content: '', error: data.error?.message || 'Failed to fetch from OpenAI' };
        }


        return { content: data.choices[0].message.content };
    } catch (error) {
        console.error("callOpenAI Catch Error:", error);
        return { content: '', error: error instanceof Error ? error.message : 'Unknown error' };
    }
}
