import React from 'react';
import { createRoot } from 'react-dom/client';
import { LiminalDesktop } from './LiminalDesktop';
import { StepGridPreview } from './grid/StepGridPreview';
import './style.css';

const gridPreview = import.meta.env.DEV
  && new URLSearchParams(window.location.search).get('preview') === 'grid';

createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    {gridPreview ? <StepGridPreview/> : <LiminalDesktop/>}
  </React.StrictMode>,
);