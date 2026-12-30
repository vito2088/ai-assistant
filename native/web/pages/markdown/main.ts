import {markdown} from '../../lib/features/documents/markdown'
import {root,bridge,failed} from '../../client'
bridge.request('ready',{}).then(({text})=>{
  const article = document.createElement('article')
  article.className='md-body'
  article.innerHTML = markdown(text)
  root.append(article)
  return bridge.request('mounted',{})
}).catch(failed)
