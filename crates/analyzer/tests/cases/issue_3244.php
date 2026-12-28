<?php

declare(strict_types=1);

namespace Issue3244;

/** @param array{id: string} $row */
function not_identical_null_last(array $row): void
{
    // @mago-expect analysis:undefined-string-array-index
    // @mago-expect analysis:redundant-condition-given-docblock-type
    // @mago-expect analysis:docblock-type-contradiction
    if ($row['owner'] !== null) {
    }

    // @mago-expect analysis:mixed-argument
    echo strlen($row['owner']);
}

/** @param array{id: string} $row */
function not_identical_null_first(array $row): void
{
    // @mago-expect analysis:undefined-string-array-index
    // @mago-expect analysis:redundant-condition-given-docblock-type
    // @mago-expect analysis:docblock-type-contradiction
    if (null !== $row['owner']) {
    }

    // @mago-expect analysis:mixed-argument
    echo strlen($row['owner']);
}

/** @param array{id: string} $row */
function not_equal_null_first(array $row): void
{
    // @mago-expect analysis:undefined-string-array-index
    // @mago-expect analysis:null-operand
    // @mago-expect analysis:null-operand
    // @mago-expect analysis:redundant-condition-given-docblock-type
    // @mago-expect analysis:docblock-type-contradiction
    if (null != $row['owner']) {
    }

    // @mago-expect analysis:mixed-argument
    echo strlen($row['owner']);
}

/** @param array{id: string} $row */
function identical_null_first(array $row): void
{
    // @mago-expect analysis:undefined-string-array-index
    // @mago-expect analysis:redundant-condition-given-docblock-type
    // @mago-expect analysis:redundant-condition-given-docblock-type
    if (null === $row['owner']) {
    }

    // @mago-expect analysis:mixed-argument
    echo strlen($row['owner']);
}

/** @param array{id: string} $row */
function equal_null_first(array $row): void
{
    // @mago-expect analysis:undefined-string-array-index
    // @mago-expect analysis:null-operand
    // @mago-expect analysis:null-operand
    // @mago-expect analysis:redundant-condition-given-docblock-type
    // @mago-expect analysis:redundant-condition-given-docblock-type
    if (null == $row['owner']) {
    }

    // @mago-expect analysis:mixed-argument
    echo strlen($row['owner']);
}
