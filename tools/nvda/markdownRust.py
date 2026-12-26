# A plugin for a disposable NVDA: reads the test window line by line, as "say all" does, and then
# reads the line of the caret each time Markdown Rust moves it. It never sends keys or gestures.
import os

import api
import controlTypes
import core
import eventHandler
import globalPluginHandler
import NVDAObjects.UIA
import speech
import textInfos
import UIAHandler
import winUser
from logHandler import log


def editor(element):
	walker = UIAHandler.handler.clientObject.RawViewWalker
	pending = [element]
	while pending:
		current = pending.pop(0)
		child = walker.GetFirstChildElementBuildCache(current, UIAHandler.handler.baseCacheRequest)
		while child:
			if child.cachedControlType == UIAHandler.UIA_EditControlTypeId:
				return child
			pending.append(child)
			child = walker.GetNextSiblingElementBuildCache(child, UIAHandler.handler.baseCacheRequest)


class GlobalPlugin(globalPluginHandler.GlobalPlugin):
	def __init__(self):
		super().__init__()
		core.callLater(1500, self.read)

	def read(self):
		try:
			window = winUser.user32.FindWindowW(None, os.environ["MR_WINDOW"])
			element = UIAHandler.handler.clientObject.ElementFromHandleBuildCache(
				window, UIAHandler.handler.baseCacheRequest
			)
			obj = NVDAObjects.UIA.UIA(UIAElement=editor(element))
			log.info(f"MR focus: {api.getFocusObject().role!r} {api.getFocusObject().name!r}")
			log.info(f"MR object: {obj.role!r} {obj.name!r} {type(obj).__name__} {sorted(s.name for s in obj.states)}")
			speech.speakObject(obj, reason=controlTypes.OutputReason.FOCUS)
			line = obj.makeTextInfo(textInfos.POSITION_FIRST)
			line.expand(textInfos.UNIT_LINE)
			for index in range(60):
				log.info(f"MR line {index}")
				speech.speakTextInfo(line, unit=textInfos.UNIT_LINE, reason=controlTypes.OutputReason.SAYALL)
				if not line.move(textInfos.UNIT_LINE, 1):
					break
				line.expand(textInfos.UNIT_LINE)
			log.info("MR read")
			# Windows gives the keyboard focus only to the visible desktop, so NVDA would ignore this
			# window. Tell it which text has the focus; the caret events that follow are the real ones.
			eventHandler.shouldAcceptEvent = lambda *args, **kwargs: True
			UIAHandler.handler.addLocalEventHandlerGroupToElement(obj.UIAElement)
			api.setFocusObject(obj)
		except Exception:
			log.exception("MR failed")

	def event_caret(self, obj, nextHandler):
		try:
			log.info(f"MR caret event {type(obj).__name__} {obj.role!r}")
			line = obj.makeTextInfo(textInfos.POSITION_CARET)
			character = line.copy()
			character.expand(textInfos.UNIT_CHARACTER)
			line.expand(textInfos.UNIT_LINE)
			log.info(f"MR caret: character {character.text!r} line {line.text!r}")
			speech.speakTextInfo(line, unit=textInfos.UNIT_LINE, reason=controlTypes.OutputReason.CARET)
		except Exception:
			log.exception("MR caret failed")
		nextHandler()
