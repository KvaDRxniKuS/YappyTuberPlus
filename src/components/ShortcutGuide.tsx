import {Keyboard} from 'lucide-react';
/** Quick entry opens the same Settings section, not a second shortcut catalogue. */
export function ShortcutGuide(){return <button title="Клавиши и сочетания" aria-label="Клавиши и сочетания" onClick={()=>window.dispatchEvent(new Event('yappy-open-shortcuts'))}><Keyboard size={17}/></button>;}
