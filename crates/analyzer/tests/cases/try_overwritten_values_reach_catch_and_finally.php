<?php

declare(strict_types=1);

/**
 * @throws RuntimeException
 */
function try_overwritten_values_may_throw(): void
{
    throw new RuntimeException();
}

/**
 * @throws RuntimeException
 */
function try_overwritten_item_reaches_finally(): void
{
    $state = [];
    try {
        $state['status'] = 'download';
        try_overwritten_values_may_throw();
        $state['status'] = 'done';
    } finally {
        if (isset($state['status']) && $state['status'] === 'download') {
            echo 'failed';
        }
    }
}

/**
 * @throws RuntimeException
 */
function try_overwritten_variable_reaches_finally(): void
{
    $status = 'start';
    try {
        $status = 'download';
        try_overwritten_values_may_throw();
        $status = 'done';
    } finally {
        if ($status === 'download') {
            echo 'failed';
        }
    }
}

function try_overwritten_values_reach_catch(): void
{
    $status = 'start';
    $state = [];
    try {
        $status = 'download';
        $state['status'] = 'download';
        try_overwritten_values_may_throw();
        $status = 'done';
        $state['status'] = 'done';
    } catch (RuntimeException) {
        if ($status === 'download' || ($state['status'] ?? null) === 'download') {
            echo 'failed';
        }
    }
}
