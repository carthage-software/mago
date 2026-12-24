<?php

declare(strict_types=1);

function global_forgets_the_items_of_the_local(): void
{
    $c = ['x' => 1];
    if ($c['x'] === rand(0, 1)) {
        global $c;
        // @mago-expect analysis:mixed-array-access
        if ($c['x'] === 2) {
            echo '2';
        }
    }
}

function global_forgets_clauses_on_the_local(string $s, int $o): void
{
    if ($s === 'a' || $o === 1) {
        global $s;
        if ($s !== 'a') {
            if ($o !== 1) {
                echo 'neither';
            }
        }
    }
}
