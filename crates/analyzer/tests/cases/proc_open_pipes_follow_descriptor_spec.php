<?php

declare(strict_types=1);

function proc_open_standard_pipes(string $command): string
{
    $pipes = [];
    $process = proc_open($command, [0 => ['pipe', 'r'], 1 => ['pipe', 'w'], 2 => ['pipe', 'w']], $pipes);
    if (!is_resource($process)) {
        return '';
    }

    fclose($pipes[0]);
    $output = (string) stream_get_contents($pipes[1]);
    fclose($pipes[1]);
    fclose($pipes[2]);
    proc_close($process);

    return $output;
}

function proc_open_extra_descriptors(string $command): void
{
    $pipes = [];
    $process = proc_open(
        $command,
        [0 => ['pipe', 'r'], 1 => ['file', '/tmp/output.log', 'a'], 2 => ['redirect', 1], 3 => ['socket']],
        $pipes,
    );
    if (!is_resource($process)) {
        return;
    }

    fclose($pipes[0]);
    fclose($pipes[3]);

    // @mago-expect analysis:undefined-int-array-index,null-argument
    fclose($pipes[1]);

    proc_close($process);
}
