import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import '../components/tokens.css';
import '../components/global.css';
import { Application } from './Application';

const root = document.getElementById('root');
if (!root) throw new Error('The root element is missing');

createRoot(root).render(
  <StrictMode>
    <Application />
  </StrictMode>,
);
