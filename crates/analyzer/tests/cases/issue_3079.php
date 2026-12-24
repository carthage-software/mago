<?php

declare(strict_types=1);

function issue_3079(): bool
{
    $ia = [0, 0, 0, 0];
    while ($id = mt_rand(0, 100)) {
        if (!$ia[0]) {
            $ia[0] = $id;
            continue;
        }

        if (!$ia[1]) {
            $ia[1] = $id;
            continue;
        }

        $ia[2] = $ia[3];
        $ia[3] = $id;
    }

    return $ia[2] ? true : false;
}
