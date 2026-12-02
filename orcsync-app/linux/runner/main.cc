#include "my_application.h"

#include <cstdlib>
#include <cstring>
#include <gdk/gdk.h>
#include <link.h>
#include <sys/mman.h>
#include <unistd.h>

namespace {

// Flutter 3.50's FlCompositorOpenGLShader (used on NVIDIA GPUs where
// glBlitFramebuffer is disabled) defines vertex_data positions over [-1, 1]
// while composite_layer() passes offset = (2*x/w) - 1, shifting the viewport
// into the bottom-left quadrant. If the loaded libflutter_linux_gtk.so still
// contains the unpatched [-1, 1] quad in rodata, patch it in memory to [0, 2]
// before GTK/FlView initializes.
int PatchFlutterOpenGLShaderQuad(struct dl_phdr_info* info,
                                 size_t /*size*/,
                                 void* /*data*/) {
  if (!info->dlpi_name ||
      std::strstr(info->dlpi_name, "libflutter_linux_gtk.so") == nullptr) {
    return 0;
  }

  static const float kBuggyQuad[24] = {
      -1.0f, -1.0f, 0.0f, 0.0f, 1.0f, 1.0f,  1.0f, 1.0f, -1.0f, 1.0f, 0.0f, 1.0f,
      -1.0f, -1.0f, 0.0f, 0.0f, 1.0f, -1.0f, 1.0f, 0.0f, 1.0f,  1.0f, 1.0f, 1.0f,
  };
  static const float kFixedQuad[24] = {
      0.0f, 0.0f, 0.0f, 0.0f, 2.0f, 2.0f, 1.0f, 1.0f, 0.0f, 2.0f, 0.0f, 1.0f,
      0.0f, 0.0f, 0.0f, 0.0f, 2.0f, 0.0f, 1.0f, 0.0f, 2.0f, 2.0f, 1.0f, 1.0f,
  };

  const size_t page_size = static_cast<size_t>(sysconf(_SC_PAGESIZE));
  for (int i = 0; i < info->dlpi_phnum; ++i) {
    const ElfW(Phdr)& phdr = info->dlpi_phdr[i];
    if (phdr.p_type != PT_LOAD || (phdr.p_flags & PF_R) == 0) {
      continue;
    }
    auto* seg_start =
        reinterpret_cast<unsigned char*>(info->dlpi_addr + phdr.p_vaddr);
    void* match =
        memmem(seg_start, phdr.p_memsz, kBuggyQuad, sizeof(kBuggyQuad));
    if (match != nullptr) {
      uintptr_t addr = reinterpret_cast<uintptr_t>(match);
      uintptr_t page_start = addr & ~(page_size - 1);
      uintptr_t page_end =
          (addr + sizeof(kBuggyQuad) + page_size - 1) & ~(page_size - 1);
      if (mprotect(reinterpret_cast<void*>(page_start), page_end - page_start,
                   PROT_READ | PROT_WRITE) == 0) {
        std::memcpy(match, kFixedQuad, sizeof(kFixedQuad));
        int prot = PROT_READ;
        if (phdr.p_flags & PF_W) prot |= PROT_WRITE;
        if (phdr.p_flags & PF_X) prot |= PROT_EXEC;
        mprotect(reinterpret_cast<void*>(page_start), page_end - page_start,
                 prot);
      }
      return 1;
    }
  }
  return 0;
}

}  // namespace

int main(int argc, char** argv) {
  dl_iterate_phdr(PatchFlutterOpenGLShaderQuad, nullptr);

  setenv("GDK_BACKEND", "x11", 0);
  gdk_set_allowed_backends("x11,*");

  g_autoptr(MyApplication) app = my_application_new();
  return g_application_run(G_APPLICATION(app), argc, argv);
}
