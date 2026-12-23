import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import '../components/tokens.css';
import '../components/global.css';
import { initializeTheme } from '../components/theme';
import { Application } from './Application';

const root = document.getElementById('root');
if (!root) throw new Error('The root element is missing');

// Before the first render, so that the page is never painted in another theme.
initializeTheme();

createRoot(root).render(
  <StrictMode>
    <Application />
  </StrictMode>,
);
