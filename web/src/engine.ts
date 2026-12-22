// Entry point for the server, which runs the rules, the export and the tools with an embedded
// JavaScript engine. Everything goes in and out as JSON text.
import { TOOLS, ToolError, callTool } from './lib/tools';
import { upgrade } from './lib/upgrade';

Object.assign(globalThis, {
  engine: {
    tools: () => JSON.stringify(TOOLS),
    /** Returns the changed design, or none if the call changed nothing. */
    call(design: string, name: string, args: string): string {
      const before = upgrade(JSON.parse(design));
      try {
        const { design: after, result } = callTool(before, name, JSON.parse(args));
        return JSON.stringify({ ...(after !== before && { design: after }), result });
      } catch (error) {
        if (error instanceof ToolError) return JSON.stringify({ error: error.message });
        throw error;
      }
    },
  },
});
