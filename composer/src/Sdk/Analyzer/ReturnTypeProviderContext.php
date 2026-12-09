<?php

declare(strict_types=1);

namespace Mago\Sdk\Analyzer;

use Mago\Sdk\CancellationTokenInterface;
use Mago\Sdk\PHPVersion;

/**
 * @api
 * @mago-expect lint:excessive-parameter-list
 */
final class ReturnTypeProviderContext
{
    public function __construct(
        public readonly PHPVersion $phpVersion,
        public readonly Codebase $codebase,
        public readonly Invocation $invocation,
        public readonly TypeComparator $types,
        public readonly CancellationTokenInterface $cancellation,
        /**
         * Whether the user enabled `strict-arithmetic`: int arithmetic that may overflow then also gives a float.
         */
        public readonly bool $strictArithmetic = false,
    ) {}
}
