<?php

declare(strict_types=1);

namespace Mago\Tests\Sdk\Fixtures;

use Mago\Sdk\Analyzer\Plugin;
use Mago\Sdk\Analyzer\PluginDefinition;
use Mago\Sdk\Analyzer\PluginRegistry;
use Mago\Sdk\Extension;
use Mago\Sdk\Worker;

use function dirname;

require_once dirname(__DIR__, 4) . '/vendor/autoload.php';

/**
 * @mago-expect lint:file-name
 */
final class ClassInitializerPlugin implements Plugin
{
    public function getDefinition(): PluginDefinition
    {
        return new PluginDefinition(
            identifier: 'class-initializer-proof',
            name: 'Class initializer proof',
            description: 'Exercises native declarative class initializer resolution.',
        );
    }

    public function register(PluginRegistry $registry): void
    {
        $registry->registerClassInitializer('FrameworkTestCase', 'setUp');
        $registry->registerAttributedClassInitializer('FrameworkTestCase', 'FrameworkBefore');
    }
}

(new Worker(new Extension(
    identifier: 'mago/class-initializer-proof',
    name: 'Mago class initializer extension fixture',
    version: '1.0.0',
    analyzerPlugins: [new ClassInitializerPlugin()],
)))->run();
