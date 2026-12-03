#pragma once

#include "Aliases.hpp"
#include "I18n.hpp"

#include <GLFW/glfw3.h>

#include <future>

/// Runs one task at a time on its own thread. `done` runs on the UI thread, from poll().
class TaskRunner {
   public:
    template <class Work, class Done>
    void run(Work work, Done done) {
        if (busy()) {
            return;
        }

        using Outcome = std::invoke_result_t<Work&>;

        std::future<Outcome> future = std::async(std::launch::async, [work = std::move(work)]() mutable -> Outcome {
            Outcome outcome{ Err(translate("Out of memory.")) };

            try {
                outcome = work();
            } catch (const std::bad_alloc&) {
                // Keeps the out-of-memory error.
            } catch (const std::exception& error) {
                outcome = Err(string{ error.what() });
            }

            glfwPostEmptyEvent();
            return outcome;
        });

        // std::function needs a copyable target, so the move-only future and done live behind a shared_ptr.
        auto pending = std::make_shared<Pending<Outcome, Done>>(std::move(future), std::move(done));
        step = [pending]() -> bool {
            if (pending->future.wait_for(std::chrono::seconds{ 0 }) != std::future_status::ready) {
                return false;
            }

            pending->done(pending->future.get());
            return true;
        };
    }

    [[nodiscard]] auto busy() const -> bool { return static_cast<bool>(step); }

    void poll() {
        if (!step) {
            return;
        }

        // Taken out first: done may start the next task.
        std::function<bool()> current = std::move(step);
        step = nullptr;

        if (!current()) {
            step = std::move(current);
        }
    }

   private:
    template <class Outcome, class Done>
    struct Pending {
        std::future<Outcome> future;
        Done done;
    };

    /// Returns false until the task has finished and its done callback has run. Destroying it waits for the thread.
    std::function<bool()> step;
};
