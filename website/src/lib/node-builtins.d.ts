declare module 'node:fs' {
  export function existsSync(path: string): boolean;
  export function readFileSync(path: string, encoding: 'utf8'): string;
  export function mkdirSync(path: string, options?: { recursive?: boolean }): void;
  export function writeFileSync(path: string, data: string, encoding: 'utf8'): void;
  const fs: {
    existsSync: typeof existsSync;
    readFileSync: typeof readFileSync;
    mkdirSync: typeof mkdirSync;
    writeFileSync: typeof writeFileSync;
  };
  export default fs;
}

declare module 'node:path' {
  export function resolve(...paths: string[]): string;
  export function dirname(path: string): string;
  const path: {
    resolve: typeof resolve;
    dirname: typeof dirname;
  };
  export default path;
}

declare const process: {
  cwd(): string;
};
