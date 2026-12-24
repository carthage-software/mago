<?php

declare(strict_types=1);

function for_update_previous_chain(?Throwable $e): void
{
    for ($f = $e; $f instanceof Throwable; $f = $f->getPrevious()) {
        echo $f->getMessage();
    }
}

function for_update_still_checked(): void
{
    for ($i = 0; $i < 3; $i = strlen($i)) {
        echo $i;
    }
}
