import { lazy, Suspense } from 'react';
import { Sidebar } from './components/Sidebar';
import { ChatInterface } from './components/ChatInterface';
import { useStore } from './store/useStore';
import { ErrorBoundary } from './components/ErrorBoundary';

// Lazy load modals since they're not always visible
const SettingsModal = lazy(() => import('./components/SettingsModal').then(m => ({ default: m.SettingsModal })));
const OnboardingModal = lazy(() => import('./components/OnboardingModal').then(m => ({ default: m.OnboardingModal })));

function App() {
    const theme = useStore((state) => state.theme);

    return (
        <div className={`flex h-screen font-sans overflow-hidden ${theme === 'dark' ? 'dark' : ''} bg-white dark:bg-gray-900 text-gray-900 dark:text-white`}>
            <ErrorBoundary>
                <Sidebar />
                <ChatInterface />
                <Suspense fallback={null}>
                    <SettingsModal />
                    <OnboardingModal />
                </Suspense>
            </ErrorBoundary>
        </div>
    );
}

export default App;
