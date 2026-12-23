// Web Analytics Dev by Don PELY — React entry point.
import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import './lib/design/fonts.css';

ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
