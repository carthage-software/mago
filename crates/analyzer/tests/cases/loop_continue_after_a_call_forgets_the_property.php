<?php

declare(strict_types=1);

final class LoopContinueJob
{
    public bool $failed = false;
}

function loop_continue_run_step(LoopContinueJob $job, string $step): void
{
    if ($step === '') {
        $job->failed = true;
    }
}

/**
 * @param list<string> $steps
 */
function loop_continue_run_skipped(LoopContinueJob $job, array $steps): void
{
    $job->failed = false;
    foreach ($steps as $step) {
        if ($job->failed) {
            break;
        }

        if ($step === 'skip') {
            loop_continue_run_step($job, $step);
            continue;
        }

        echo $step;
    }
}

/**
 * @param list<string> $steps
 */
function loop_continue_run_while(LoopContinueJob $job, array $steps): void
{
    $job->failed = false;
    $i = 0;
    while ($i < 10) {
        $i++;
        if ($job->failed) {
            break;
        }

        if (($steps[$i] ?? '') === 'skip') {
            loop_continue_run_step($job, 'skip');
            continue;
        }

        echo $i;
    }
}
