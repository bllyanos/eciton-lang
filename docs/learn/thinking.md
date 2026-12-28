# Thinking in actors

You know how to write an actor. This chapter is about a harder question: *which ones should there be?*

There is no compiler for that. A program with one actor too many works, and one with too few does too, until many people come. So here you learn from examples, good ones and bad ones:

- [Do you need an actor?](need-an-actor.md) Five programs that work, and still are a bad idea.
- [Designing a chat](designing-a-chat.md) From a few sentences on paper to actors, step by step, with the alternatives that were rejected.
- [A dashboard that never waits](dashboard.md) How a real program was built, and the bugs that were found in it.

If you take only one sentence along, take this one, and fill in the gaps for every actor that you are about to write:

> *This one looks after* ____ *, and while it is busy,* ____ *has to wait.*
