<?php

declare(strict_types=1);

/** @return list<string> */
function trace_calls(Throwable $error): array
{
    $calls = [];
    foreach ($error->getTrace() as $frame) {
        $calls[] = ($frame['class'] ?? '') . ($frame['type'] ?? '') . $frame['function'];
    }

    return $calls;
}

function trace_file_may_be_missing(Exception $error): void
{
    foreach ($error->getTrace() as $frame) {
        echo $frame['file']; // @mago-expect analysis:possibly-undefined-string-array-index
        echo $frame['file'] ?? '[internal function]', $frame['line'] ?? 0;
    }
}

function trace_args_may_be_missing(Error $error): int
{
    return count($error->getTrace()[0]['args'] ?? []);
}

function backtrace_caller(): ?string
{
    return debug_backtrace(DEBUG_BACKTRACE_IGNORE_ARGS, 2)[1]['function'] ?? null;
}

function backtrace_object(): ?object
{
    return debug_backtrace()[0]['object'] ?? null;
}
